import json
import os
import secrets
import sqlite3
import tempfile
import unittest
import urllib.request
import urllib.error
import server


def call(op, key="", **fields):
    req = dict(op=op, key=key, **fields)
    if os.getenv("CALEPIN_TEST_LIVE") == "1":
        r = urllib.request.Request("https://calepinnote.net/api", json.dumps(req).encode(),
                                   {"Content-Type":"application/json"})
        try:
            with urllib.request.urlopen(r, timeout=10) as f:
                return json.load(f)
        except urllib.error.HTTPError as e:
            raise server.Error(e.code) from e
    return server.transact(req)


class Sharing(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        server.DATABASE = tmp.name + "/test.db"
        with sqlite3.connect(server.DATABASE) as db:
            db.executescript(server.SCHEMA)

    def create(self, mode):
        link = call("create", title="Test Calepin", name="A", body="α\n🍏", mode=mode)
        self.addCleanup(self.cleanup, link["key"])
        return link["key"], link["invite"]

    def cleanup(self, key):
        try:
            call("revoke", key)
        except server.Error as e:
            self.assertEqual(e.status, 404)

    def test_read_only(self):
        key, invite = self.create("read")
        view = call("read", invite)
        self.assertNotIn(key, json.dumps(view))
        self.assertFalse(view["mine"])
        self.assertEqual(view["body"], "α\n🍏")
        for op in ("append", "revoke", "update", "remove", "archive"):
            with self.assertRaises(server.Error) as err:
                call(op, invite, mine=True, mode="write")
            self.assertEqual(err.exception.status, 403)
        self.assertTrue(call("read", key)["mine"])

    def test_collaboration(self):
        key, invite = self.create("write")
        msg = dict(name="B", text="Ajout", author=secrets.token_hex(24), nonce="1")
        for _ in range(2):
            view = call("append", invite, **msg)
        self.assertEqual(len(view["posts"]), 1)
        post = view["posts"][0]
        self.assertEqual(post["color"], 1)
        self.assertNotIn(msg["author"], json.dumps(view))
        for op in ("remove","revoke","update"):
            with self.assertRaises(server.Error):
                call(op, invite, id=post["id"])
        call("append", key, text="Réponse", nonce="2")
        view = call("update", key, name="A", title="Suite", body="Nouveau")
        self.assertEqual([p["color"] for p in view["posts"]], [1,0])
        view = call("remove", key, id=post["id"])
        self.assertEqual(len(view["posts"]), 1)
        call("revoke", key)
        for access in (key,invite):
            with self.assertRaises(server.Error) as err:
                call("read", access)
            self.assertEqual(err.exception.status, 404)

    def test_isolation(self):
        a, _ = self.create("write")
        b, _ = self.create("read")
        post = call("append", a, text="A", nonce="1")["posts"][0]
        call("remove", b, id=post["id"])
        self.assertEqual(len(call("read", a)["posts"]), 1)
