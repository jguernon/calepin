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
    req.setdefault("proof", "P" * 43)
    req.setdefault("name", "Visitor")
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

    def test_owner_erase(self):
        key, link = self.create("write")
        call("read", link)
        session = secrets.token_urlsafe(32)
        pid = call("write", link, text="Pains et lait", session=session)["active"]
        args = dict(post=pid, before="Pains et lait", text="Pains")
        other, _ = self.create("read")
        for who, change, code in [(link, {}, 403), (other, {}, 412),
                                  (key, {"before": "Pains"}, 412),
                                  (key, {"text": "Café"}, 400)]:
            with self.assertRaises(server.Error) as err:
                call("erase", who, **{**args, **change})
            self.assertEqual(err.exception.status, code)
        result = call("erase", key, **args)
        self.assertEqual(result["posts"][0]["text"], "Pains")
        self.assertEqual(result["posts"][0]["name"], "Visitor")
        self.assertEqual(call("erase", key, post=0, before="α\n🍏", text="🍏")["body"], "🍏")
        self.assertFalse(call("erase", key, post=pid, before="Pains", text="")["posts"])
        self.assertFalse(call("read", link, session=session)["posts"])

    def test_collaborative_tasks(self):
        owner, invite = self.create("write")
        call("update", owner, title="Test", body="α\n  + [ ] Café\n")
        call("read", invite)
        task = dict(post=0, line=1, label="Café", done=True)
        self.assertEqual(call("task", invite, **task)["body"], "α\n  + [x] Café\n")
        with self.assertRaises(server.Error) as stale:
            call("task", invite, **dict(task, label="Autre"))
        self.assertEqual(stale.exception.status, 412)
        session = secrets.token_urlsafe(32)
        post = call("write", invite, session=session, text="* [X] Thé")["active"]
        task = dict(post=post, line=0, label="Thé", done=False)
        self.assertEqual(call("task", owner, **task)["posts"][0]["text"], "* [ ] Thé")
        other, reader = self.create("read")
        call("read", reader)
        for key, status in ((other,412), (reader,403)):
            with self.assertRaises(server.Error) as denied:
                call("task", key, **task)
            self.assertEqual(denied.exception.status, status)

    def test_tasks_continue_between_people(self):
        owner, invite = self.create("write")
        call("update", owner, title="Courses", body="- [ ] Pains\n- [ ] Cuicui\n\n")
        call("read", invite)
        session = secrets.token_urlsafe(32)
        raw = "\n- Test\n- Test 2\n"
        result = call("write", invite, session=session, text=raw)
        post = result["active"]
        expected = "\n- [ ] Test\n- [ ] Test 2\n"
        self.assertEqual(result["posts"][0]["text"], expected)
        self.assertEqual(call("read", owner)["posts"][0]["text"], expected)
        if os.getenv("CALEPIN_TEST_LIVE") != "1":
            with sqlite3.connect(server.DATABASE) as db:
                self.assertEqual(db.execute("SELECT content FROM posts WHERE id=?", (post,)).fetchone()[0], raw)
        result = call("task", owner, post=post, line=2, label="Test 2", done=True)
        self.assertEqual(result["posts"][0]["text"], expected.replace("[ ] Test 2", "[x] Test 2"))
        next_session = secrets.token_urlsafe(32)
        result = call("write", owner, session=next_session, text="• Lait\n  + Café\n\n- exemple")
        self.assertEqual(result["posts"][1]["text"], "- [ ] Lait\n  - [ ] Café\n\n- exemple")
        result = call("write", invite, session=secrets.token_urlsafe(32), text="- puce ordinaire")
        self.assertEqual(result["posts"][2]["text"], "- puce ordinaire")
        original = "Texte\n- Test\n- Test 2"
        result = call("write", invite, session=session, text=original)
        self.assertEqual(result["posts"][0]["text"], original)
        with self.assertRaises(server.Error) as stale:
            call("task", owner, post=post, line=1, label="Test", done=True)
        self.assertEqual(stale.exception.status, 412)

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
        call("read", invite)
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

    def test_inline(self):
        key, invite = self.create("write")
        call("read", invite)
        other = call("invite", key)["invite"]
        call("read", other, proof="B"*43)
        a = dict(session=secrets.token_hex(16), author=secrets.token_hex(16), name="A")
        b = dict(a, author=secrets.token_hex(16), name="B", proof="B"*43)
        first = call("write", invite, text="a", **a)
        call("write", other, text="b", **b)
        result = call("write", invite, text="a2", **a)
        self.assertEqual(first["active"], result["active"])
        self.assertEqual([p["text"] for p in result["posts"]], ["a2","b"])
        self.assertEqual(call("read", invite, **a)["active"], first["active"])
        self.assertIsNone(call("read", key)["active"])
        self.assertNotIn(a["session"], json.dumps(result))
        empty = call("write", invite, text="", **a)
        self.assertEqual([p["text"] for p in empty["posts"]], ["b"])
        _, view = self.create("read")
        with self.assertRaises(server.Error) as e:
            call("write", view, text="no", **a)
        self.assertEqual(e.exception.status, 403)

    @unittest.skipIf(os.getenv("CALEPIN_TEST_LIVE") == "1", "local cookie test")
    def test_cookie(self):
        header = server.browser_request({"op":"browser"}, None)
        for flag in ("HttpOnly", "Secure", "SameSite=Strict", "Path=/", "Max-Age=31536000"):
            self.assertIn(flag, header)
        cookie = header.split(";")[0]
        self.assertEqual(server.browser_request({"op":"browser"}, cookie), header)
        _, link = self.create("write")
        def open_with(c):
            req = dict(web=True, op="read", key=link, name="Web")
            server.browser_request(req, c)
            return server.transact(req)
        with self.assertRaises(server.Error) as err:
            open_with("")
        self.assertEqual(err.exception.status, 428)
        self.assertEqual(open_with(cookie)["title"], open_with(cookie)["title"])
        with self.assertRaises(server.Error) as err:
            open_with(server.browser_request({"op":"browser"}, None).split(";")[0])
        self.assertEqual(err.exception.status, 409)

    @unittest.skipIf(os.getenv("CALEPIN_TEST_LIVE") == "1", "local database")
    def test_existing_link_race(self):
        from concurrent.futures import ThreadPoolExecutor
        from threading import Barrier
        owner, invite = self.create("write")
        with sqlite3.connect(server.DATABASE) as db:
            db.execute("DROP TABLE seats")
            db.executescript(server.SCHEMA)
        start = Barrier(2)
        def claim(proof):
            start.wait()
            try:
                call("read", invite, proof=proof)
                return 200
            except server.Error as err:
                return err.status
        with ThreadPoolExecutor(2) as pool:
            self.assertEqual(sorted(pool.map(claim, ["X"*43, "Y"*43])), [200, 409])
        with sqlite3.connect(server.DATABASE) as db:
            db.executescript(server.SCHEMA)
        self.assertEqual(call("read", owner)["used"], 1)

    def test_reopen_invitation(self):
        owner, first = self.create("write")
        self.assertEqual(call("invite", owner, first=first)["invite"], first)
        self.assertEqual(call("read", owner)["seats"], 1)
        args = dict(first=first, additional=True, expected=1)
        second = call("invite", owner, **args)
        self.assertTrue(second["created"])
        self.assertNotEqual(second["invite"], first)
        self.assertEqual(call("invite", owner, **args)["invite"], second["invite"])
        self.assertEqual(call("invite", owner, first=first)["invite"], second["invite"])
        self.assertEqual(call("read", owner)["seats"], 2)
        call("read", second["invite"])
        self.assertEqual(call("invite", owner, first=first)["invite"], first)
        call("read", first)
        third = call("invite", owner, first=first)
        self.assertEqual(third["seats"], 3)
        self.assertEqual(call("invite", owner, first=first)["invite"], third["invite"])

    def test_unique_seats(self):
        key, invite = self.create("write")
        with self.assertRaises(server.Error):
            call("read", invite, proof="")
        self.assertEqual(call("read", key)["used"], 0)
        call("read", invite)
        call("read", invite)
        self.assertTrue(call("read", key)["first_used"])
        for op in ("read", "write", "append", "invite"):
            with self.assertRaises(server.Error):
                call(op, invite, proof="X"*43, text="test", session="Z"*32)
        with self.assertRaises(server.Error):
            call("invite", invite)
        other = call("invite", key)["invite"]
        self.assertNotEqual(invite, other)
        self.assertEqual(call("read", key)["seats"], 2)
        self.assertNotIn("seats", call("read", other, proof="X"*43))
        self.assertEqual(call("read", key)["used"], 2)
        call("revoke", key)
        for link in (invite, other):
            with self.assertRaises(server.Error) as e:
                call("read", link)
            self.assertEqual(e.exception.status, 404)

    def test_isolation(self):
        a, _ = self.create("write")
        b, _ = self.create("read")
        post = call("append", a, text="A", nonce="1")["posts"][0]
        call("remove", b, id=post["id"])
        self.assertEqual(len(call("read", a)["posts"]), 1)
