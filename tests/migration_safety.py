"""Run from the Linux repo root after cargo build -p swytchdrive.
Uses the repo's fake only. Each case gets a new temporary HOME and synthetic records.
Exit 1 means at least one expected safety property did not hold.
"""
import base64
import json
import os
from pathlib import Path
import subprocess
import tempfile

root = Path.cwd()
binary = root / "target/debug/swytchdrive"
fake = root / "tests/fake_swy.py"
assert binary.is_file() and fake.is_file(), "Run inside a built SwytchDrive checkout"
a, b, c = "a@example.com", "b@example.com", "c@example.com"
results = []

def record(name, success, detail):
    print(("PASS " if success else "FAIL ") + name + " | " + detail, flush=True)
    results.append(success)

def check(folder, case):
    home = folder / "state"
    state = folder / "fake.json"
    stub = folder / "swy"
    stub.write_text('#!/bin/sh\nexec python3 -I "$FAKE_SCRIPT" "$@"\n')
    stub.chmod(0o700)
    (folder / "xdg-open").symlink_to("/usr/bin/true")
    env = dict(PATH=f"{folder}:/usr/bin:/bin", HOME=str(folder), SWYTCHDRIVE_HOME=str(home),
               SWYTCHDRIVE_PASSPHRASE="throwaway", SWYTCHDRIVE_SWY=str(stub),
               FAKE_STATE=str(state), FAKE_SCRIPT=str(fake))
    def run(args, yes=False, allow_error=False, **extra):
        cmd = [str(binary), *args.split()]
        if yes:
            cmd = ["script", "-qec", '"$FAKE_BIN" ' + args, "/dev/null"]
        r = subprocess.run(cmd, input="y\n" if yes else "", text=True, capture_output=True,
                           env=dict(env, FAKE_BIN=str(binary), **extra), timeout=90)
        if r.returncode and not allow_error:
            raise RuntimeError((args, r.stdout, r.stderr))
        return r.stdout.strip()
    def save(data):
        state.write_text(json.dumps(data))
    def read():
        return json.loads(state.read_text())
    raw = b"From: x@example.com\r\nSubject: example\r\n\r\nsynthetic"
    save(dict(methods=[], connected={"swytchdrive-source": a, "swytchdrive-dest": b},
              limits={a: 20<<30,b:20<<30,c:20<<30},
              dest_list=str(home/"swy-project/.swytchcode/integrations/lists/dest_accounts.txt"),
              files={"one":dict(name="photo.jpg",mime="image/jpeg",parents=["rootA"],size=123,
                                md5="abc123",owner=a,perms={},pending=None)},
              mail={a:dict(labels={},messages={"one":dict(raw=base64.urlsafe_b64encode(raw).decode().rstrip("="),
                                                         labels=["INBOX"],msgid=None)})}))
    run("setup")
    Path(read()["dest_list"]).write_text(b+"\n")
    if case == "drive":
        run("scan")
        run("plan --mode copy")
        project = home / "swy-project/.swytchcode"
        for file, message in [(project/"integrations/policies.json", "Local policy pack differs"),
                              (project/"tooling.json", "Drive schema mismatch")]:
            original = file.read_text()
            changed = json.loads(original)
            if file.name == "policies.json":
                changed["defaults"]["on_no_match"] = "allow"
            else:
                props = changed["tools"]["drive.file.permissions.create"]["inputs"][0]["body"]["schema"]["properties"]
                props["emailAddress"]["type"] = "boolean"
            file.write_text(json.dumps(changed))
            before = read()
            result = run("move", yes=True, allow_error=True)
            assert message in result and before == read(), result
            assert not (project/"integrations/lists/job_files.txt").read_text()
            file.write_text(original)
            record(message, True, "no provider call or open job list")
        run("move",yes=True)
        assert "1 of 1 items verified" in run("verify")
        data=read()
        copy=next(v for v in data["files"].values() if v["owner"]==b and v["name"]=="photo.jpg")
        copy["trashed"]=True
        save(data)
        verification=run("verify")
        record("Verify rejects a trashed B copy","1 of 1 items verified" not in verification,verification)
        run("cleanup on")
        review=run("cleanup review")
        if "TR-01" in review:
            run("cleanup trash TR-01",yes=True)
        files=read()["files"]
        record("Cleanup preserves A when B copy is trashed",not files["one"].get("trashed"),
               "trash flags "+str({k:v.get("trashed",False) for k,v in files.items()}))
    else:
        run("mail connect dest --email "+b)
        run("mail plan")
        if case == "rebind":
            run("mail connect dest --email "+c, FAKE_B=c)
            result=run("mail move",yes=True,allow_error=True)
            data=read()
            count=len(data["mail"].get(c, {}).get("messages", {}))
            record("Mail stops after destination changes",count==0 and "differ from this plan" in result,"planned B, then connected C, imports into C = "+str(count))
        else:
            run("mail move",yes=True,allow_error=True,FAKE_LOSE_IMPORT_REPLY_EVERY="1")
            assert len(read()["mail"][b]["messages"])==1
            result=run("mail move",yes=True,allow_error=True)
            count=len(read()["mail"][b]["messages"])
            record("Lost reply without Message-ID avoids duplicate",count==1 and "Import outcome uncertain" in result,"1 source message, copies in B = "+str(count))
            print("After resume | "+run("mail verify"),flush=True)

for case in ["drive","rebind","retry"]:
    with tempfile.TemporaryDirectory() as tmp:
        check(Path(tmp),case)
raise SystemExit(0 if all(results) else 1)
