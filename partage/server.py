"""Calepin's public copy service. Bind to loopback behind the TLS proxy."""
import base64
import hashlib
import hmac
from http.cookies import SimpleCookie, CookieError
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
CREATE TABLE IF NOT EXISTS seats (
 invitation TEXT PRIMARY KEY, note INTEGER NOT NULL REFERENCES notes ON DELETE CASCADE,
 holder TEXT
);
CREATE INDEX IF NOT EXISTS seats_by_note ON seats(note);
CREATE TABLE IF NOT EXISTS invite_seeds (
 invitation TEXT PRIMARY KEY REFERENCES seats(invitation) ON DELETE CASCADE,
 seed TEXT NOT NULL
);
INSERT OR IGNORE INTO seats(invitation, note) SELECT guest, id FROM notes;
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


CHECKBOX = re.compile(r"(\s*[-+*] \[)([ xX])(\].*)")
BULLET = re.compile(r"(\s*)[-+*•](\s+)(\S.*)")


def shared_blocks(db, note, body):
    """Carry a checklist across authors without rewriting stored contributions."""
    last = body.rstrip().rsplit("\n", 1)[-1]
    continuing = bool(CHECKBOX.fullmatch(last))
    for pid, author, name, raw in db.execute(
            "SELECT id,author,name,content FROM posts WHERE note=? ORDER BY id", (note,)):
        lines = raw.split("\n")
        # Blank lines at block boundaries are common after pressing Enter.
        # Inside a contribution they deliberately break a list.
        size = len(raw)
        previous = None
        for i, line in enumerate(lines):
            if not line.strip():
                continue
            if previous is not None and i > previous + 1:
                continuing = False
            previous = i
            if CHECKBOX.fullmatch(line):
                continuing = True
            elif continuing and size + 4 <= 4000 and (item := BULLET.fullmatch(line)):
                lines[i] = item[1] + "- [ ]" + item[2] + item[3]
                size += 4
            else:
                continuing = False
        yield pid, author, name, raw, "\n".join(lines)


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
        db.execute("INSERT INTO seats(invitation,note) SELECT guest,id FROM notes WHERE owner=?",
                   (token({"k":key}, "k"),))
        return {"key": key, "invite": invite}

    key = token(req, "key")
    row = db.execute("SELECT id,owner,name,title,body,mode FROM notes WHERE owner=?", (key,)).fetchone()
    mine = row is not None
    if not mine:
        seat = db.execute("SELECT note,holder FROM seats WHERE invitation=?", (key,)).fetchone()
        if not seat:
            raise Error(404)
        if op not in ("read", "append", "write", "task"):
            raise Error(403)
        if not req.get("proof"):
            raise Error(426)
        holder = token(req, "proof")
        if holder == key:
            raise Error(403)
        if seat[1] is None:
            if op != "read":
                raise Error(403)
            # BEGIN IMMEDIATE serializes the first two readers. A failed request rolls back.
            author_name(req)
            db.execute("UPDATE seats SET holder=? WHERE invitation=? AND holder IS NULL", (holder, key))
        elif not secrets.compare_digest(holder, seat[1]):
            raise Error(409)
        row = db.execute("SELECT id,owner,name,title,body,mode FROM notes WHERE id=?", (seat[0],)).fetchone()
    if not row:
        raise Error(404)
    note, owner, name, title, body, mode = row
    if op == "invite" and mine:
        # Derive repeatable links from the submitted owner key and a public random
        # seed. The database still holds no usable invitation or owner secret.
        def derive(seed):
            raw = hmac.new(req["key"].encode(), ("calepin/invite/v1/" + seed).encode(), "sha256").digest()
            return base64.urlsafe_b64encode(raw).decode().rstrip("=")

        total, used = db.execute("SELECT COUNT(*),COUNT(holder) FROM seats WHERE note=?", (note,)).fetchone()
        extra = req.get("additional") is True and req.get("expected") == total
        pending = db.execute("SELECT seed FROM seats JOIN invite_seeds USING(invitation) "
                             "WHERE note=? AND holder IS NULL ORDER BY seats.rowid DESC LIMIT 1", (note,)).fetchone()
        if not extra:
            if pending:
                return dict(invite=derive(pending[0]), seats=total, used=used, created=False)
            if req.get("first"):
                first = token(req, "first")
                if db.execute("SELECT 1 FROM seats WHERE note=? AND invitation=? AND holder IS NULL",
                              (note, first)).fetchone():
                    return dict(invite=req["first"], seats=total, used=used, created=False)
        seed = secrets.token_urlsafe(32)
        invitation = derive(seed)
        digest = token({"i":invitation}, "i")
        db.execute("INSERT INTO seats(invitation,note) VALUES (?,?)", (digest,note))
        db.execute("INSERT INTO invite_seeds VALUES (?,?)", (digest,seed))
        return dict(invite=invitation, seats=total+1, used=used, created=True)
    if op == "erase":
        # Guest requests are rejected above, before a seat can be claimed.
        post = req.get("post")
        if type(post) is not int or not 0 <= post < 2**63 or "text" not in req:
            raise Error(400)
        visible = body
        if post:
            visible = next((text for pid, _, _, _, text in shared_blocks(db, note, body)
                            if pid == post), None)
        if visible is None or req.get("before") != visible:
            raise Error(412)
        # Only deletion is allowed, never insert words under someone else's name.
        text = field(req, "text", len(visible), optional=True)
        remaining = iter(visible)
        if len(text) >= len(visible) or not all(c in remaining for c in text):
            raise Error(400)
        if not post:
            body = text
            db.execute("UPDATE notes SET body=? WHERE id=?", (body, note))
        elif text.strip():
            db.execute("UPDATE posts SET content=? WHERE note=? AND id=?", (text, note, post))
        else:
            db.execute("DELETE FROM posts WHERE note=? AND id=?", (note, post))
        op = "read"
    if op == "task":
        if not mine and mode != "write":
            raise Error(403)
        post, line, done = (req.get(k) for k in ("post", "line", "done"))
        if (type(post) is not int or not 0 <= post < 2**63 or
                type(line) is not int or line < 0 or type(done) is not bool):
            raise Error(400)
        raw = visible = body
        if post:
            for pid, _, _, raw, visible in shared_blocks(db, note, body):
                if pid == post:
                    break
            else:
                raise Error(412)
        # Validate against exactly what the app saw. Persist only the selected line.
        lines = raw.split("\n")
        match = line < len(lines) and CHECKBOX.fullmatch(visible.split("\n")[line])
        if not match or match[3][1:].strip() != req.get("label"):
            raise Error(412)
        lines[line] = match[1] + ("x" if done else " ") + match[3]
        updated = "\n".join(lines)
        if post:
            db.execute("UPDATE posts SET content=? WHERE note=? AND id=?", (updated, note, post))
        else:
            body = updated
            db.execute("UPDATE notes SET body=? WHERE id=?", (body, note))
        op = "read"
    # A random editing session can only revise its own paragraph. Never expose
    # its capability to readers or accept a public post id as authorization.
    active = None
    if op == "write" or (op == "read" and "session" in req):
        author = owner if mine else holder
        session = "edit:" + token(req, "session")
        if op == "write":
            if not mine and mode != "write":
                raise Error(403)
            label = name if mine else author_name(req)
            text = field(req, "text", 4000, optional=True)
            args = (note, author, session)
            if not text.strip():
                db.execute("DELETE FROM posts WHERE note=? AND author=? AND nonce=?", args)
            elif not db.execute("UPDATE posts SET content=?, name=? WHERE note=? AND author=? AND nonce=?",
                                (text, label, *args)).rowcount:
                if db.execute("SELECT COUNT(*) FROM posts WHERE note=?", (note,)).fetchone()[0] >= 250:
                    raise Error(507)
                db.execute("INSERT INTO posts(note,author,name,content,nonce) VALUES(?,?,?,?,?)",
                           (note, author, label, text, session))
        match = db.execute("SELECT id FROM posts WHERE note=? AND author=? AND nonce=?",
                           (note, author, session)).fetchone()
        active = match[0] if match else None
    elif op == "append":
        if not mine and mode != "write":
            raise Error(403)
        author = owner if mine else holder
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
    for pid, author, label, _, text in shared_blocks(db, note, body):
        index = authors.setdefault(author, len(authors))
        posts.append(dict(id=pid, color=index, name=label if index else name, text=text))
    result = dict(mine=mine, active=active, mode=mode, name=name, title=title, body=body, posts=posts)
    if mine:
        total, used = db.execute("SELECT COUNT(*), COUNT(holder) FROM seats WHERE note=?", (note,)).fetchone()
        result.update(seats=total, used=used, first_used=db.execute(
            "SELECT holder IS NOT NULL FROM seats JOIN notes ON guest=invitation WHERE notes.id=?", (note,)).fetchone()[0] == 1)
    return result


def transact(req):
    with closing(sqlite3.connect(DATABASE)) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        db.execute("PRAGMA secure_delete=ON")
        db.execute("BEGIN IMMEDIATE")
        return handle(db, req)


COOKIE = "__Host-Calepin"


def browser_request(req, header):
    """One persistent browser secret, never in URLs or script-visible storage."""
    cookies = SimpleCookie()
    try:
        cookies.load(header or "")
    except CookieError:
        pass
    cookie = cookies.get(COOKIE)
    secret = cookie.value if cookie and re.fullmatch(r"[a-zA-Z0-9_-]{43}", cookie.value) else None
    if req.get("op") == "browser":
        secret = secret or secrets.token_urlsafe(32)
        return f"{COOKIE}={secret}; Path=/; Max-Age=31536000; Secure; HttpOnly; SameSite=Strict"
    if req.get("web") is True:
        if not secret:
            raise Error(428)
        # Give each invitation a distinct identity, even in the same browser.
        req["proof"] = hmac.new(secret.encode(), token(req, "key").encode(), "sha256").hexdigest()


class API(BaseHTTPRequestHandler):
    # Caddy overwrites X-Forwarded-For. Only loopback can access this listener.
    counters = {}

    def do_POST(self):
        cookie = None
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
            create = req.get("op") in ("create", "invite")
            bucket = (self.headers.get("X-Forwarded-For"), create)
            self.counters[bucket] = self.counters.get(bucket, 0) + 1
            if self.counters[bucket] > (10 if create else 180):
                raise Error(429)
            cookie = browser_request(req, self.headers.get("Cookie"))
            data = b"{}" if cookie else json.dumps(transact(req), ensure_ascii=False).encode()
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
        if cookie:
            self.send_header("Set-Cookie", cookie)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


if __name__ == "__main__":
    with closing(sqlite3.connect(DATABASE)) as conn:
        conn.executescript(SCHEMA)
    HTTPServer(("127.0.0.1", 8371), API).serve_forever()
