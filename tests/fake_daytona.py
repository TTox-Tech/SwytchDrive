#!/usr/bin/env python3
"""A stand-in for both Daytona APIs (v2 at /, v0 at /v0), for tests/e2e.sh. Prints its port.

Every change is listed in the JSON file named on the command line.
"""
import json
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

KEY = "Bearer dtn_e2e_0123456789abcdef"
IDS = ["old-agent", "ci-runner", "still-running"]
made, status, log = {}, {}, []


def row(i):
    archived = i != "still-running"
    return {"v0_id": i, "name": i, "status": "archived" if archived else "started", "class": "container", "importable": archived,
            "reason": None if archived else "not_archived", "labels": {}, "cpu": 1, "memory_gib": 1, "disk_gib": 3,
            "imported_sandbox_id": made.get(i), "last_backup_at": "2026-12-30T10:00:00Z"}


class Daytona(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def out(self, code, body):
        body = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def changed(self, what):
        log.append(what)
        with open(sys.argv[1], "w") as f:
            json.dump(log, f)

    def path_parts(self):
        return self.path.split("?")[0].strip("/").split("/")

    def do_GET(self):
        p = self.path_parts()
        if self.headers["Authorization"] != KEY:
            return self.out(401, {"code": "UNAUTHORIZED", "message": "no"})
        if p == ["migration", "v0", "sandboxes"]:
            return self.out(200, {"sandboxes": [row(i) for i in IDS], "next_cursor": None})
        if p[:2] == ["v0", "sandbox"] and len(p) == 3:
            return self.out(200, {"env": {"A": "value-that-must-not-be-kept"}, "user": "daytona", "networkBlockAll": False,
                                  "autoStopInterval": 15, "volumes": [{"volumeId": "v", "mountPath": "/data"}]})
        if p[0] == "sandboxes" and p[-1] == "network-policy":
            return self.out(200, {"desired": None})
        if p[0] == "sandboxes" and p[1] in status:
            return self.out(200, {"status": status[p[1]], "cores_max": 1, "memory_mib": 1024, "disk_mib": 3072, "user": "daytona",
                                  "imported_from": {"platform": "v0", "id": p[1][4:]}, "lifecycle_policy": {"idle_expiry_seconds": 900}})
        self.out(404, {"code": "NOT_FOUND", "message": "no"})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or "{}")
        p = self.path_parts()
        if self.headers["Authorization"] != KEY:
            return self.out(401, {"code": "UNAUTHORIZED", "message": "no"})
        if p[-1] == "stop" and p[1] in status:
            status[p[1]] = "stopped"
            self.changed(f"stop {p[1]}")
            return self.out(202, {"id": p[1], "status": "stopping"})
        if p[:3] == ["migration", "v0", "sandboxes"] and p[-1] == "import" and body == {"force": False}:
            new, existing = "sbx_" + p[3], p[3] in made
            made[p[3]] = new
            status.setdefault(new, "running")
            self.changed(f"import {p[3]}")
            return self.out(200 if existing else 201, {"sandbox_id": new, "image_id": "img", "status": "queued", "existing": existing,
                                                       "v0_labeled": True, "warnings": [], "secret_env_vars": [] if existing else ["GITHUB_TOKEN"]})
        self.out(404, {"code": "NOT_FOUND", "message": "no"})


server = HTTPServer(("127.0.0.1", 0), Daytona)
print(server.server_port, flush=True)
server.serve_forever()
