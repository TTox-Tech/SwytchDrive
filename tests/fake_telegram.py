#!/usr/bin/env python3
"""A fake Telegram Bot API on 127.0.0.1 for the approvals e2e test.

Prints its port, then serves /bot<token>/<method>. Test controls:
  /ctl/say?text=...     the owner (chat 42) sends the bot a message
  /ctl/tap?mode=...     how approval requests are answered: ok, no, stranger-then-ok, none
  /ctl/log              every message the bot sent, as JSON
"""
import json, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, parse_qs

OWNER, STRANGER = 42, 666
lock = threading.Lock()
updates, sent, mode, next_id = [], [], ["ok"], [1]


def push(u):
    u["update_id"] = next_id[0]
    next_id[0] += 1
    updates.append(u)


def tap(who, data):
    push({"callback_query": {"id": f"cq{next_id[0]}", "from": {"id": who}, "data": data}})


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def reply(self, obj):
        b = json.dumps(obj).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self):
        u = urlparse(self.path)
        q = {k: v[0] for k, v in parse_qs(u.query).items()}
        with lock:
            if u.path == "/ctl/say":
                push({"message": {"chat": {"id": OWNER, "type": "private"}, "from": {"id": OWNER}, "text": q["text"]}})
            elif u.path == "/ctl/tap":
                mode[0] = q["mode"]
            elif u.path == "/ctl/log":
                return self.reply(sent)
        self.reply({"ok": True})

    def do_POST(self):
        method = self.path.rsplit("/", 1)[1]
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])) or b"{}")
        with lock:
            if method == "getMe":
                return self.reply({"ok": True, "result": {"username": "fake_bot"}})
            if method == "sendMessage":
                sent.append(body["text"])
                kb = body.get("reply_markup", {}).get("inline_keyboard")
                if kb:
                    ok, no = kb[0][0]["callback_data"], kb[0][1]["callback_data"]
                    if mode[0] == "stranger-then-ok":
                        tap(STRANGER, ok)
                        tap(OWNER, ok)
                    elif mode[0] in ("ok", "no"):
                        tap(OWNER, ok if mode[0] == "ok" else no)
                return self.reply({"ok": True, "result": {"message_id": len(sent)}})
            if method == "editMessageText":
                sent.append(body["text"])
                return self.reply({"ok": True, "result": True})
            if method == "answerCallbackQuery":
                return self.reply({"ok": True, "result": True})
            if method == "getUpdates":
                off = body.get("offset", 0)
                if off < 0:
                    got = updates[off:]
                else:
                    del updates[: sum(1 for x in updates if x["update_id"] < off)]
                    got = list(updates)
        if method == "getUpdates":
            if not got and body.get("timeout"):
                time.sleep(0.05)
            return self.reply({"ok": True, "result": got})
        self.reply({"ok": False, "description": "unknown method"})


srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
print(srv.server_address[1], flush=True)
srv.serve_forever()
