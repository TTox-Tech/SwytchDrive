"""What a move carries over, waits for and lets the person fix, against the fake swy.
Run from the repo root after cargo build -p swytchdrive. Exit 1 when a check fails.
"""
import base64
import json
from pathlib import Path
import subprocess
import tempfile

root = Path.cwd()
binary, fake = root / "target/debug/swytchdrive", root / "tests/fake_swy.py"
assert binary.is_file() and fake.is_file(), "Run inside a built SwytchDrive checkout"
A, B = "a@example.com", "b@example.com"
FOLDER, SHORTCUT = "application/vnd.google-apps.folder", "application/vnd.google-apps.shortcut"
failed = []


def check(name, ok, detail=""):
    print(("PASS " if ok else "FAIL ") + name + ("" if ok else f" | {detail}"), flush=True)
    if not ok:
        failed.append(name)


class Case:
    def __init__(self, folder, files=None, mail=None):
        self.home, self.state = folder / "state", folder / "fake.json"
        stub = folder / "swy"
        stub.write_text('#!/bin/sh\nexec python3 -I "$FAKE_SCRIPT" "$@"\n')
        stub.chmod(0o700)
        (folder / "xdg-open").symlink_to("/usr/bin/true")
        self.env = dict(PATH=f"{folder}:/usr/bin:/bin", HOME=str(folder), SWYTCHDRIVE_HOME=str(self.home), SWYTCHDRIVE_PASSPHRASE="throwaway",
                        SWYTCHDRIVE_SWY=str(stub), FAKE_STATE=str(self.state), FAKE_SCRIPT=str(fake), FAKE_BIN=str(binary))
        lists = self.home / "swy-project/.swytchcode/integrations/lists"
        self.save(dict(methods=[], connected={"swytchdrive-source": A, "swytchdrive-dest": B}, limits={A: 20 << 30, B: 20 << 30},
                       dest_list=str(lists / "dest_accounts.txt"), files=files or {}, mail=mail or {}))
        self.run("setup")
        (lists / "dest_accounts.txt").write_text(B + "\n")

    def save(self, data):
        self.state.write_text(json.dumps(data))

    def read(self):
        return json.loads(self.state.read_text())

    def run(self, args, yes=False, ok=True, **extra):
        cmd = ["script", "-qec", '"$FAKE_BIN" ' + args, "/dev/null"] if yes else [str(binary), *args.split()]
        r = subprocess.run(cmd, input="y\n" if yes else "", text=True, capture_output=True, env=dict(self.env, **extra), timeout=120)
        if ok and r.returncode:
            raise RuntimeError((args, r.stdout, r.stderr))
        return r.stdout + r.stderr

    def in_b(self, name):
        return [x for x in self.read()["files"].values() if x["owner"] == B and x["name"] == name]


def item(name, parent, mime="image/jpeg", owner=A, md5="abc", **more):
    return dict(name=name, mime=mime, parents=[parent], size=0 if mime == FOLDER else 10, md5=None if mime.startswith("application/vnd.google") else md5, owner=owner, perms={}, pending=None, **more)


def case(fn):
    with tempfile.TemporaryDirectory() as tmp:
        fn(Path(tmp))


def carried_over(tmp):
    c = Case(tmp, {
        "F": item("Photos", "rootA", FOLDER, modified="2020-01-01T00:00:00Z", starred=True),
        "p1": item("p1.jpg", "F", modified="2019-05-05T10:00:00Z", description="at the sea", starred=True),
        "p2": item("p2.jpg", "F"),
        "doc": item("notes", "rootA", "application/vnd.google-apps.document", modified="2021-02-02T00:00:00Z", description="minutes"),
        "s1": item("to p1", "F", SHORTCUT, shortcutDetails={"targetId": "p1"}),
        "s2": item("to nowhere", "rootA", SHORTCUT, shortcutDetails={"targetId": "elsewhere"}),
        "s3": item("to folder", "rootA", SHORTCUT, shortcutDetails={"targetId": "F"})})
    c.run("scan")
    plan = c.run("plan")
    check("The plan names the shortcut that can't come", "to nowhere (shortcut to something outside this plan)" in plan, plan)
    check("The plan says what a copy leaves behind", "Comments and older versions stay with the originals" in plan, plan)
    c.run("move", yes=True)
    p1, doc, photos = c.in_b("p1.jpg")[0], c.in_b("notes")[0], c.in_b("Photos")[0]
    check("A copy keeps its date, description and star", (p1["modified"], p1.get("description"), p1["starred"]) == ("2019-05-05T10:00:00Z", "at the sea", True), p1)
    check("A Google file keeps its date and description", (doc["modified"], doc.get("description")) == ("2021-02-02T00:00:00Z", "minutes"), doc)
    check("A folder keeps its date and star", (photos["modified"], photos["starred"]) == ("2020-01-01T00:00:00Z", True), photos)
    ids = {k: x for k, x in c.read()["files"].items() if x["owner"] == B}
    target = lambda name: ids.get(c.in_b(name)[0]["shortcutDetails"]["targetId"], {}).get("name")
    check("Shortcuts point at B's own copies", (target("to p1"), target("to folder")) == ("p1.jpg", "Photos"), ids)
    check("Everything verifies, shortcuts too", "6 of 6 items verified" in c.run("verify"), c.run("verify"))
    check("No access is left behind", not any(B in x["perms"].values() for x in c.read()["files"].values()))


def copy_again(tmp):
    c = Case(tmp, {"one": item("one.jpg", "rootA"), "two": item("two.jpg", "rootA", md5="def")})
    c.run("scan")
    c.run("plan")
    c.run("move", yes=True, FAKE_BAD_COPY="one")
    out = c.run("verify")
    check("A damaged copy is reported, not counted as done", "1 of 2 items verified" in out and "one.jpg: checksum differs" in out, out)
    c.run("move", yes=True)
    check("Resuming alone does not copy it again", len(c.in_b("one.jpg")) == 1)
    c.run("copy-again")
    c.run("move", yes=True)
    check("Copy again makes one new copy and keeps the old", sorted(x["md5"] for x in c.in_b("one.jpg")) == ["abc", "damaged"] and len(c.in_b("two.jpg")) == 1, c.in_b("one.jpg"))
    out = c.run("verify")
    check("The new copy verifies", "2 of 2 items verified" in out, out)
    check("Nothing left to copy again", "Run Verify first" in c.run("copy-again", ok=False))
    # A edits the file after the plan, and B loses its copy.
    s = c.read()
    s["files"]["two"]["md5"] = "edited"
    next(x for x in s["files"].values() if x["owner"] == B and x["name"] == "two.jpg")["trashed"] = True
    c.save(s)
    out = c.run("verify")
    check("A copy in B's Trash can be made again", "two.jpg: no longer at the destination" in out, out)
    c.run("copy-again")
    c.run("move", yes=True)
    out = c.run("verify")
    check("The new copy is compared with what A has now", "2 of 2 items verified" in out, out)


def access(tmp):
    files = {}
    for f in ("X", "Y"):
        files[f] = item(f, "rootA", FOLDER)
        files.update({f"{f}{n}": item(f"{f}{n}.jpg", f) for n in (1, 2)})
    c = Case(tmp, files)
    c.run("scan")
    c.run("plan")
    shared = lambda: sorted(k for k, x in c.read()["files"].items() if x["owner"] == A and B in x["perms"].values())
    c.run("move", yes=True, FAKE_FAIL_COPY="X1")
    check("One failed file keeps no folder shared", shared() == [], shared())
    c.run("move", yes=True)
    check("The failed file is shared again, copied and closed", len(c.in_b("X1.jpg")) == 1 and shared() == [], shared())


def shared_drives(tmp):
    in_drive = lambda name, parent, mime="image/jpeg", drive="D1": {**item(name, parent, mime, owner=None), "drive": drive}
    c = Case(tmp, {"m": item("mine.jpg", "rootA"), "T": in_drive("Team", "D1", FOLDER), "t1": in_drive("t1.jpg", "T"),
                   "x1": in_drive("x1.jpg", "D2", drive="D2"), "z1": in_drive("z1.jpg", "D3", drive="D3")})
    data = c.read()
    # B is a member of the first drive, not of the others. The third lets nobody share outside it.
    data["drives"] = {"D1": {"name": "Sales", "members": [A, B]}, "D2": {"name": "Design", "members": [A]}, "D3": {"name": "Legal", "members": [A], "closed": True}}
    c.save(data)
    check("Shared drives stay out unless asked for", "1 items" in c.run("scan"))
    check("The scan lists shared drives when asked", "8 items" in c.run("scan --shared-drives on"))
    top = c.run("ls")
    check("Each shared drive is a folder with its name", all(f"{d}/" in top for d in ("Sales", "Design", "Legal")), top)
    plan = c.run("plan --mode transfer")
    check("A shared drive's file is copied, never handed over", "someone else" not in plan, plan)
    moved = c.run("move", yes=True, ok=False)
    check("Files come from a drive B is in and from one A may share", [len(c.in_b(f"{x}.jpg")) for x in ("t1", "x1", "z1")] == [1, 1, 0], c.read()["files"])
    files = c.read()["files"]
    check("Only the file B could not open was shared, and the share is closed", files["t1"]["perms"] == {} and files["x1"]["perms"] == {}, files["x1"])
    check("A drive that forbids sharing says what to do", "Add it there as Viewer" in moved, moved)
    data = c.read()
    data["drives"]["D3"]["members"].append(B)
    c.save(data)
    c.run("move", yes=True, ok=False)
    check("After adding B to it, a retry copies the rest", len(c.in_b("z1.jpg")) == 1)


def access_now(tmp):
    c = Case(tmp, {"F": item("F", "rootA", FOLDER), **{f"f{n}": item(f"f{n}.jpg", "F") for n in range(4)}})
    c.run("scan")
    c.run("plan")
    open_to_b = lambda: sorted(k for k, x in c.read()["files"].items() if x["owner"] == A and B in x["perms"].values())
    # Without the call that removes access the move leaves its share open.
    tooling = c.home / "swy-project/.swytchcode/tooling.json"
    whole = tooling.read_text()
    less = json.loads(whole)
    less["tools"].pop("drive.file.permissions.delete")
    tooling.write_text(json.dumps(less))
    c.run("move", yes=True, FAKE_FAIL_COPY="f1")
    check("The share stays open while it can't be removed", open_to_b() == ["F"], open_to_b())
    check("Remove access says why it can't", "does not offer the call" in c.run("remove-access", ok=False))
    tooling.write_text(whole)
    out = c.run("remove-access")
    check("Remove access now works on an unfinished move", "can no longer read" in out and open_to_b() == [], out)
    c.run("move", yes=True)
    check("The move still finishes after it", all(len(c.in_b(f"f{n}.jpg")) == 1 for n in range(4)) and open_to_b() == [])


def speed(tmp):
    c = Case(tmp, {f"f{n}": item(f"f{n}.jpg", "rootA") for n in range(6)})
    c.run("scan")
    c.run("plan")
    out = c.run("move", yes=True, FAKE_SPEED_LIMIT_EVERY="4")
    check("Our own speed limit makes the move wait, not fail", c.read()["held"] > 0 and all(len(c.in_b(f"f{n}.jpg")) == 1 for n in range(6)) and "0 failed" in out, out)


def mail(tmp):
    raw = lambda n, mid: base64.urlsafe_b64encode((f"From: x@example.com\r\nSubject: {n}\r\n" + (f"Message-ID: <{mid}>\r\n" if mid else "") + "\r\nhi").encode()).decode().rstrip("=")
    msg = lambda n, mid=None: dict(raw=raw(n, mid), labels=["INBOX"], msgid=mid)
    c = Case(tmp, mail={A: dict(labels={}, messages={"m1": msg("1"), "m2": msg("2"), "m3": msg("3", "three@x"), "m4": msg("4")})})
    c.run(f"mail connect source --email {A}")
    c.run(f"mail connect dest --email {B}")
    c.run("mail plan")
    box = lambda: len(c.read()["mail"].get(B, {}).get("messages", {}))
    c.run("mail move", yes=True, ok=False, FAKE_LOSE_IMPORT_REPLY_EVERY="1")
    check("The first import lost its answer", box() == 1)
    out = c.run("mail move", yes=True)
    check("One unsure message does not hold up the rest", box() == 4 and "UNSURE" in out and "3 of 4 imported" in out, out)
    check("It is not sent twice on the next run", c.run("mail move", yes=True) and box() == 4)
    check("A new plan is refused until it is settled", "half done" in c.run("mail plan", ok=False))
    c.run("mail settle --found there")
    out = c.run("mail status")
    check("The person's answer settles it", "4 of 4 imported" in out, out)
    c.run("mail plan")
    c.run("mail move", yes=True, ok=False, FAKE_LOSE_IMPORT_REPLY_EVERY=str(c.read()["imports"] + 1))
    before = box()
    c.run("mail settle --found skip")
    c.run("mail move", yes=True)
    check("Skip leaves it out and the rest goes on", box() == before + 3, box())


def trial(tmp):
    kinds = [("a.jpg", "image/jpeg"), ("b.pdf", "application/pdf"), ("c.mp4", "video/mp4"), ("d.jpg", "image/jpeg"), ("e.jpg", "image/jpeg"), ("f.pdf", "application/pdf")]
    c = Case(tmp, {"F": item("F", "rootA", FOLDER), "G": item("G", "rootA", FOLDER), **{n: item(n, "F", mime) for n, mime in kinds}, "g.bin": item("g.bin", "G", "application/octet-stream")})
    c.run("scan")
    c.run("plan")
    out = c.run("move --first 3", yes=True)
    in_b = lambda: sorted(x["name"] for x in c.read()["files"].values() if x["owner"] == B and x["mime"] != FOLDER)
    first = in_b()
    check("Three files of different types go first, checked", "3 of 3 files are right" in out and len(first) == 3 and len({n.split(".")[1] for n in first}) == 3, (out, first))
    check("No access to the originals stays open", not [k for k, x in c.read()["files"].items() if x["owner"] == A and B in x["perms"].values()])
    check("The plan can still be replaced after a test", "half done" not in c.run("plan", ok=False))
    c.run("move --first 3", yes=True)
    c.run("move", yes=True)
    again = [n for n in in_b()]
    check("The full move goes on without copying them twice", len(again) == 3 + 7 and sorted(set(again)) == sorted([n for n, _ in kinds] + ["g.bin"]), again)


def filters(tmp):
    c = Case(tmp, {"F": item("F", "rootA", FOLDER), "G": item("G", "rootA", FOLDER), "new.jpg": item("new.jpg", "F", modified="2026-02-01T10:00:00Z"), "old.jpg": item("old.jpg", "G", modified="2019-02-01T10:00:00Z"), "new.mp4": item("new.mp4", "F", "video/mp4", modified="2026-02-01T10:00:00Z")})
    c.run("scan")
    spec = dict(version=1, name="Photos since 2020", source=dict(kind="google_drive", account=A), destination=dict(kind="google_drive", account=B), scope=dict(filter=dict(after="2020-01-01", types=["photos"])))
    path = tmp / "spec.json"
    path.write_text(json.dumps(spec))
    out = c.run(f"spec --set {path}")
    check("The summary says what the filter keeps", "changed from 2020-01-01, only photos" in out, out)
    c.run("plan --spec")
    c.run("move", yes=True)
    names = sorted(x["name"] for x in c.read()["files"].values() if x["owner"] == B)
    check("Only the matching file and its folder arrive", "new.jpg" in names and "F" in names and not {"G", "old.jpg", "new.mp4"} & set(names), names)
    path.write_text(json.dumps(dict(spec, scope=dict(filter=dict(after="2026-02-31")))))
    check("A day that does not exist is refused", "Filter dates" in c.run(f"spec --set {path}", ok=False))


def share_again(tmp):
    anna, team, link = dict(type="user", role="writer", emailAddress="anna@example.org"), dict(type="group", role="reader", emailAddress="team@example.org"), dict(type="anyone", role="reader")
    ben = dict(type="user", role="reader", emailAddress="ben@example.net")
    c = Case(tmp, {"F": item("F", "rootA", FOLDER, access=[anna]), "one": item("one.jpg", "F"), "two": item("two.jpg", "F", access=[team, link]), "three": item("three.jpg", "rootA", access=[ben])})
    c.run("scan")
    c.run("plan")
    calls = lambda: len((c.home / "calls.log").read_text().splitlines())
    before = calls()
    out = c.run("people")
    check("The people table names everyone and the link", all(w in out for w in ("anna@example.org", "team@example.org", "anyone with the link", "ben@example.net")), out)
    c.run("people")
    check("One listing serves the table until the next scan", calls() == before + 2, calls() - before)
    spec = dict(version=1, name="Share", source=dict(kind="google_drive", account=A), destination=dict(kind="google_drive", account=B), share=dict(people=["anna@example.org", "team@example.org"]))
    path = tmp / "spec.json"
    path.write_text(json.dumps(spec))
    out = c.run(f"spec --set {path}")
    check("The summary says who gets access", "shared again with 2 people" in out, out)
    c.run("plan --spec")
    out = c.run("move", yes=True, FAKE_REFUSE_SHARE="team@example.org")
    got = lambda name: [(a["emailAddress"], a["role"], a["mail"]) for a in c.in_b(name)[0].get("access", [])]
    check("The folder is shared once, with the same access and no email", got("F") == [("anna@example.org", "writer", False)] and got("one.jpg") == [], (got("F"), got("one.jpg")))
    check("A refused share is reported", "1 shares with other people are still missing" in out and got("two.jpg") == [], out)
    check("Someone not picked gets nothing", got("three.jpg") == [])
    c.run("share-again")
    check("Share again gives what was left", got("two.jpg") == [("team@example.org", "reader", False)] and len(got("F")) == 1, got("two.jpg"))
    lists = c.home / "swy-project/.swytchcode/integrations/lists"
    check("Nothing stays open afterwards", not any((lists / f"{n}.txt").read_text() for n in ("share_people", "share_emails", "job_files")))
    c.run("move", yes=True)
    check("Running again shares nothing twice", len(got("F")) == len(got("two.jpg")) == 1)


for fn in (shared_drives, share_again, trial, filters, carried_over, copy_again, access, access_now, speed, mail):
    print(f"-- {fn.__name__}", flush=True)
    case(fn)
raise SystemExit(1 if failed else 0)
