"""Calepin's public copy service. Bind to loopback behind the TLS proxy."""
import hashlib
import json
import os
import re
import secrets
import sqlite3
import time
from contextlib import closing
from http.server import BaseHTTPRequestHandler, HTTPServer

DATABASE = os.environ.get("CALEPIN_DB", "notes.sqlite3")
LIMIT = 256000
SCHEMA = """
CREATE TABLE IF NOT EXISTS notes (
 id INTEGER PRIMARY KEY, owner TEXT UNIQUE NOT NULL, guest TEXT UNIQUE NOT NULL,
 name TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, mode TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS posts (
 id INTEGER PRIMARY KEY AUTOINCREMENT, note INTEGER REFERENCES notes ON DELETE CASCADE,
 author TEXT NOT NULL, name TEXT NOT NULL, content TEXT NOT NULL,
 nonce TEXT NOT NULL, UNIQUE(note, author, nonce)
);
CREATE INDEX IF NOT EXISTS by_note ON posts(note, id);
"""


class Error(Exception):
    def __init__(self, status):
        self.status = status


def field(req, key, maximum, optional=False):
    val = req.get(key, "")
    if not isinstance(val, str) or len(val) > maximum or (not optional and not val.strip()):
        raise Error(400)
    val.encode()
    return val


def token(req, key):
    val = field(req, key, 64)
    if not re.fullmatch("[A-Za-z0-9_-]{32,64}", val):
        raise Error(400)
    return hashlib.sha256(val.encode()).hexdigest()


def author_name(req):
    name = field(req, "name", 40).strip()
    if not name.isprintable():
        raise Error(400)
    return name


def snapshot(req):
    title = field(req, "title", 512, True)
    body = field(req, "body", 48000, True)
    if not (title + body).strip():
        raise Error(400)
    return author_name(req), title, body


def handle(db, req):
    if not isinstance(req, dict):
        raise Error(400)
    op = req.get("op")
    if op == "create":
        mode = req.get("mode")
        if mode not in ("read", "write"):
            raise Error(400)
        key, invite = secrets.token_urlsafe(32), secrets.token_urlsafe(32)
        db.execute("INSERT INTO notes(owner,guest,name,title,body,mode) VALUES(?,?,?,?,?,?)",
                   (token({"k": key}, "k"), token({"k": invite}, "k"), *snapshot(req), mode))
        return {"key": key, "invite": invite}

    key = token(req, "key")
    row = db.execute("SELECT id,owner,name,title,body,mode FROM notes WHERE owner=? OR guest=?",
                     (key, key)).fetchone()
    if not row:
        raise Error(404)
    note, owner, name, title, body, mode = row
    mine = secrets.compare_digest(owner, key)
    if op == "append":
        if not mine and mode != "write":
            raise Error(403)
        author = owner if mine else token(req, "author")
        label = name if mine else author_name(req)
        text = field(req, "text", 4000)
        nonce = field(req, "nonce", 64)
        if db.execute("SELECT COUNT(*) FROM posts WHERE note=?", (note,)).fetchone()[0] >= 250:
            raise Error(409)
        db.execute("INSERT OR IGNORE INTO posts(note,author,name,content,nonce) VALUES(?,?,?,?,?)",
                   (note, author, label, text, nonce))
    elif op != "read":
        if not mine:
            raise Error(403)
        if op == "revoke":
            db.execute("DELETE FROM notes WHERE id=?", (note,))
            return {}
        if op == "remove" and type(req.get("id")) is int:
            db.execute("DELETE FROM posts WHERE note=? AND id=?", (note, req["id"]))
        elif op == "update":
            name, title, body = snapshot(req)
            db.execute("UPDATE notes SET name=?,title=?,body=? WHERE id=?", (name,title,body,note))
        else:
            raise Error(400)

    authors = {owner: 0}
    posts = []
    for pid, author, label, text in db.execute(
            "SELECT id,author,name,content FROM posts WHERE note=? ORDER BY id", (note,)):
        index = authors.setdefault(author, len(authors))
        posts.append(dict(id=pid, color=index, name=label if index else name, text=text))
    return dict(mine=mine, mode=mode, name=name, title=title, body=body, posts=posts)


def transact(req):
    with closing(sqlite3.connect(DATABASE)) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        db.execute("PRAGMA secure_delete=ON")
        db.execute("BEGIN IMMEDIATE")
        return handle(db, req)


class API(BaseHTTPRequestHandler):
    # Caddy overwrites X-Forwarded-For. Only loopback can access this listener.
    counters = {}

    def do_POST(self):
        try:
            if self.path != "/api" or self.headers.get_content_type() != "application/json":
                raise Error(400)
            if self.headers.get("Origin", "https://calepinnote.net") != "https://calepinnote.net":
                raise Error(403)
            length = int(self.headers.get("Content-Length", 0))
            if not 0 < length <= LIMIT:
                raise Error(413)
            req = json.loads(self.rfile.read(length))
            if not isinstance(req, dict):
                raise Error(400)
            now = int(time.time() // 60)
            if now != self.counters.get("minute"):
                self.counters.clear()
                self.counters["minute"] = now
            create = req.get("op") == "create"
            bucket = (self.headers.get("X-Forwarded-For"), create)
            self.counters[bucket] = self.counters.get(bucket, 0) + 1
            if self.counters[bucket] > (10 if create else 180):
                raise Error(429)
            data = json.dumps(transact(req), ensure_ascii=False).encode()
            status = 200
        except (ValueError, RecursionError):
            status, data = 400, b"{}"
        except Error as e:
            status, data = e.status, b"{}"
        except sqlite3.Error:
            status, data = 503, b"{}"
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


if __name__ == "__main__":
    with closing(sqlite3.connect(DATABASE)) as conn:
        conn.executescript(SCHEMA)
    HTTPServer(("127.0.0.1", 8371), API).serve_forever()
