#!/usr/bin/env python3
"""A fake `swy` + Google Drive, for end-to-end tests without real accounts.

State lives in $FAKE_STATE (JSON). It mimics the parts of Swytchcode SwytchDrive uses:
tenants, exit code 6 (policy blocked) and 7 (approval), and the Drive v3 calls.
Knobs: FAKE_CRASH_EVERY=N fails every Nth exec with a network error;
FAKE_LOSE_CREATE_REPLY_EVERY / FAKE_LOSE_COPY_REPLY_EVERY make the call but lose its answer;
FAKE_SLOW_DOWN_EVERY=N answers every Nth exec with HTTP 429;
FAKE_DROP_OFFER_EVERY=N withdraws every Nth ownership offer;
FAKE_SPEED_LIMIT_EVERY=N answers every Nth exec like a RATE_LIMITED policy (exit 6, retry_after 1);
FAKE_BAD_COPY=id,id damages the first copy of these files.
"""
import fcntl, hashlib, json, os, sys, urllib.request, uuid

STATE = os.environ["FAKE_STATE"]
EMAILS = {"swytchdrive-source": os.environ.get("FAKE_A", "a@example.com"),
          "swytchdrive-dest": os.environ.get("FAKE_B", "b@example.com")}


DRIVE_ACTIONS = {
    "drive.about.list": "about.get",
    "drive.file.list": "files.list",
    "drive.file.get": "files.get",
    "drive.file.create": "files.create",
    "drive.file.copy.create": "files.copy",
    "drive.file.update": "files.update",
    "drive.file.permissions.create": "permissions.create",
    "drive.file.permissions.get": "permissions.list",
    "drive.file.permissions.update": "permissions.update",
    "drive.file.permissions.delete": "permissions.delete",
    "drive.drive.list": "drives.list"
}


def pid_of(email):
    """Like Google: one permission id per person, the same on every file."""
    return "p-" + hashlib.sha1(email.encode()).hexdigest()[:6]


def extras(body):
    """The file fields a write may set besides its name and place."""
    return {"modified" if k == "modifiedTime" else k: body[k] for k in ("modifiedTime", "description", "starred", "shortcutDetails") if k in body}


def load():
    with open(STATE) as f:
        return json.load(f)


def save(s):
    with open(STATE, "w") as f:
        json.dump(s, f)


def out(obj, code=0):
    print(json.dumps(obj))
    sys.exit(code)


def flags(argv):
    d = {"input": {}, "param": {}, "body": None, "tenant": None}
    i = 0
    while i < len(argv):
        a = argv[i]
        if a in ("--input", "--param"):
            k, v = argv[i + 1].split("=", 1)
            d[a[2:]][k] = v
            i += 2
        elif a in ("--body", "--tenant", "--project", "--mode", "--editor"):
            d[a[2:]] = argv[i + 1]
            i += 2
        else:
            i += 1
    if d["body"]:
        # like swy: --body is a file path or inline JSON
        d["body"] = json.load(open(d["body"])) if os.path.isfile(d["body"]) else json.loads(d["body"])
    return d


def workspace(s, args):
    """`swy workspace [use NAME [--create]]`, with the words of 2.28.5. s["workspaces"] is what the
    account in use has; a test changes it to change the account."""
    mine = s.setdefault("workspaces", {})
    tj, wj = os.path.join(".swytchcode", "tooling.json"), os.path.join(".swytchcode", "workspace.json")
    cfg = json.load(open(tj)) if os.path.exists(tj) else {"mode": "production", "tools": {}}
    if not args:
        if not mine:
            print("No workspaces found for your account yet - run `swytchcode get <provider>` to create one automatically.")
            sys.exit(0)
        now = cfg.get("workspace")
        print(f"Workspace: {now} - ~/x (this project)" if now in mine else f'This project uses workspace "{now}", which doesn\'t exist - run `swytchcode workspace use {now} --create` to create it.')
        print("Your workspaces:")
        for name, uid in mine.items():
            print(f"{'*' if name == now else ' '} {name:<30} {uid}" + ("   (this project)" if name == now else ""))
        print("\nRun `swytchcode workspace use <name>` to use another one in this project.")
        sys.exit(0)
    name = args[1]
    if name not in mine:
        if "--create" not in args:
            print(f'error: no workspace named "{name}" - create it with `swytchcode workspace use {name} --create`', file=sys.stderr)
            sys.exit(1)
        mine[name] = str(uuid.uuid4())
        save(s)
    os.makedirs(".swytchcode", exist_ok=True)
    json.dump({**cfg, "workspace": name}, open(tj, "w"))
    json.dump({"workspace_uuid": mine[name], "alias": name}, open(wj, "w"))
    print(f'This project now uses workspace "{name}".')
    sys.exit(0)


def daytona_intent(step, body):
    """The two list rules of policies/daytona, then the call to SwytchDrive's listener."""
    lists = os.path.join(".swytchcode", "integrations", "lists")
    for name, file in (("import_sandbox", "daytona_sandboxes"), ("stop_sandbox", "daytona_imported")):
        if step == name and (body["sandbox"] not in open(os.path.join(lists, file + ".txt")).read().split() or body.get("force")):
            out({"error": f'blocked by policy: {body["sandbox"]} is not in {file}'}, 6)
    url = os.environ["SWYTCHCODE_BASE_URL_SWYTCHDRIVE_DAYTONA_PRODUCTION"] + "/v1/intents/" + step.replace("_", "-")
    req = urllib.request.Request(url, json.dumps(body).encode(), {"Content-Type": "application/json"})
    out({"data": json.load(urllib.request.build_opener(urllib.request.ProxyHandler({})).open(req, timeout=10))})


def main():
    argv = sys.argv[1:]
    # SwytchDrive runs several swy calls at once: one call at a time touches the state.
    # The lock is held until this process exits.
    global LOCK
    LOCK = open(STATE + ".lock", "w")
    fcntl.flock(LOCK, fcntl.LOCK_EX)
    s = load()
    if argv == ["policy", "validate"]:
        if os.getenv("FAKE_POLICY_WARNING"):
            print('field "type" is not an input of the target tool(s)', file=sys.stderr)
        sys.exit(1 if os.getenv("FAKE_POLICY_FAIL") else 0)
    if argv == ["whoami"]:
        if s.get("logged_in"):
            print("auth: user session\nemail: user@example.org\nsession: valid")
        return
    if argv == ["login"]:
        s["logged_in"] = True
        save(s)
        print("https://app.swytchcode.com/device?code=synthetic-only")
        return
    if argv == ["logout"]:
        s["logged_in"] = False
        save(s)
        return
    if argv[0] == "workspace":
        workspace(s, argv[1:])
    if argv[:2] == ["auth", "connect"]:
        # Like the server: the id saved in the project counts, whoever it belongs to.
        saved = json.load(open(".swytchcode/workspace.json"))["workspace_uuid"] if os.path.exists(".swytchcode/workspace.json") else None
        if saved and saved not in s.get("workspaces", {}).values():
            print('error: start connect: backend returned status 403: {"error":"Access denied - you do not have access to this workspace"}', file=sys.stderr)
            sys.exit(1)
        t = flags(argv)["tenant"]
        s["connected"][t] = EMAILS[t]
        save(s)
        if argv[2] == "google-drive":
            out({"authorization_url": "https://auth.swytchcode.com/?state=synthetic",
                 "provider_slug": argv[2], "tenant_id": t})
        out({"authorization_url": f"https://fake.test/connect/{t}"})
    if argv[:2] == ["auth", "disconnect"]:
        # Real swy with no valid sign-in: only --local works.
        if os.getenv("FAKE_AUTH_OFFLINE") and "--local" not in argv:
            print(f'error: cannot reach the server to disconnect {argv[2]} for end user "{flags(argv)["tenant"]}" (not logged in or no workspace found) - run `swytchcode login`, or pass --local to remove only the local copy', file=sys.stderr)
            sys.exit(1)
        # Real swy asks first. No answer means no, and it still exits 0.
        print(f"Disconnect {argv[2]}? [y/N] ", end="", file=sys.stderr)
        if sys.stdin.readline().strip().lower() != "y":
            print("Cancelled.", file=sys.stderr)
            sys.exit(0)
        if os.getenv("FAKE_DISCONNECT_FAILS"):
            print("error: server error 500", file=sys.stderr)
            sys.exit(1)
        s["connected"].pop(flags(argv)["tenant"], None)
        save(s)
        out({"ok": True})
    if argv[:2] == ["list", "methods"]:
        print("\n".join(s["methods"]))
        sys.exit(0)
    if argv[0] == "get" and len(argv) > 1:
        # Like swy get: the provider gets a manifest.json entry with default execution settings.
        mf = os.path.join(".swytchcode", "integrations", "manifest.json")
        os.makedirs(os.path.dirname(mf), exist_ok=True)
        m = json.load(open(mf)) if os.path.exists(mf) else {}
        m.setdefault(f"{argv[1]}.{argv[1]}@v3", {"version": "v3"})
        json.dump(m, open(mf, "w"))
    if argv[0] in ("init", "get"):
        sys.exit(0)
    if argv[:2] == ["add", "method"]:
        # Like real swy: only ids in the fetched bundle can be added; added ids land in tooling.json.
        tool = argv[2]
        missing = tool not in DRIVE_ACTIONS and not tool.startswith(("gmail.", "swytchdrive.daytona."))
        # FAKE_NO_DELETE=1: a catalog without the permission delete (F-158).
        if missing or (os.getenv("FAKE_NO_DELETE") and tool == "drive.file.permissions.delete"):
            print(f'Error: canonical ID "{tool}" not found in any fetched providers.')
            sys.exit(0)
        if tool not in s["methods"]:
            s["methods"].append(tool)
            save(s)
        tj = os.path.join(".swytchcode", "tooling.json")
        os.makedirs(".swytchcode", exist_ok=True)
        cfg = json.load(open(tj)) if os.path.exists(tj) else {"workspace": "fixture", "mode": "production", "tools": {}}
        properties = {
            "drive.file.permissions.create": {"type": "string", "emailAddress": "string"},
            "drive.file.update": {"name": "string", "trashed": "boolean", "appProperties": "map[STRING]STRING"},
        }.get(tool, {})
        if os.getenv("FAKE_BAD_SCHEMA"):
            properties.pop("trashed", None)
        body = {"LOCATION": "body", "schema": {"properties": {k: {"type": v} for k, v in properties.items()}}}
        cfg.setdefault("tools", {})[tool] = {"inputs": [{"body": body}]}
        json.dump(cfg, open(tj, "w"))
        sys.exit(0)
    if argv[0] != "exec":
        sys.exit(2)

    tool = argv[1]
    if tool not in s["methods"]:
        out({"error": f'tool "{tool}" is not configured in this project\'s tooling.json', "category": "not_found"}, 2)
    f = flags(argv[2:])
    if tool.startswith("swytchdrive.daytona.intent."):
        daytona_intent(tool.rsplit(".", 1)[1], f["body"])
    t = f["tenant"]
    me = s["connected"].get(t)
    if not me:
        out({"error": "tenant_not_connected"}, 1)

    s["calls"] = s.get("calls", 0) + 1
    every = int(os.environ.get("FAKE_CRASH_EVERY", "0"))
    if every and s["calls"] % every == 0:
        save(s)
        print("dial tcp: network is unreachable", file=sys.stderr)
        sys.exit(1)

    slow = int(os.environ.get("FAKE_SLOW_DOWN_EVERY", "0"))
    if slow and s["calls"] % slow == 0:
        save(s)
        out({"status_code": 429, "message": "Rate Limit Exceeded"}, 4)  # refused, nothing done

    held = int(os.environ.get("FAKE_SPEED_LIMIT_EVERY", "0"))
    if held and s["calls"] % held == 0:
        s["held"] = s.get("held", 0) + 1
        save(s)
        # The answer of swy 2.28.5 to a RATE_LIMITED policy.
        out({"error": 'blocked by policy "sd-write-speed-limit": Slowing down', "category": "rate_limit",
             "source": "policy", "retry_after": 1}, 6)

    if tool.startswith("gmail."):
        gmail(s, tool[len("gmail.users."):], f, t, me)

    files = s["files"]
    action = DRIVE_ACTIONS[tool]
    fid = f["input"].get("fileId")
    body = f["body"] or {}

    # sd-only-planned-files: writes that name a file must name one in the approved plan, or the
    # one file an approved cleanup is trashing.
    lists = os.path.dirname(s["dest_list"])
    cleanup = open(os.path.join(lists, "cleanup_files.txt")).read().split() if os.path.exists(os.path.join(lists, "cleanup_files.txt")) else []
    if action in ("files.copy", "files.update", "permissions.create", "permissions.update", "permissions.delete"):
        planned = open(os.path.join(lists, "job_files.txt")).read().split()
        if fid not in planned and fid not in cleanup:
            out({"message": "This file is not in the approved plan"}, 6)
    exact_trash = action == "files.update" and t == "swytchdrive-source" and body.get("trashed") is True
    # sd-never-trash and sd-cleanup-trash-only
    if body.get("trashed") is True and not (exact_trash and fid in cleanup):
        out({"message": "Only an approved cleanup can move a file to Trash, and only in A"}, 6)
    if fid in cleanup and action != "files.get" and not exact_trash:
        out({"message": "A file open for cleanup can only be moved to Trash in A"}, 6)

    # A file in a shared drive has no owner. Members of the drive see it, and only calls that say
    # they know shared drives find it, as Google does it.
    drives, knows = s.get("drives", {}), f["param"].get("supportsAllDrives") == "true"
    if action == "drives.list":
        out({"data": {"drives": [{"id": k, "name": d["name"]} for k, d in drives.items() if me in d["members"]]}})
    if fid in files and files[fid].get("drive") and not knows:
        out({"status_code": 404, "message": "File not found"}, 4)
    if action == "permissions.create" and fid in files and files[fid].get("drive") and drives[files[fid]["drive"]].get("closed"):
        out({"status_code": 403, "message": "sharingRestrictionNotAllowed"}, 4)

    def can_see(x, depth=0):
        if x.get("drive") and me in drives[x["drive"]]["members"]:
            return True
        # Like Drive, a file inherits the shares of the folders it sits in.
        if x["owner"] == me or me in x["perms"].values():
            return True
        return depth < 100 and any(p in files and can_see(files[p], depth + 1) for p in x["parents"])

    if action == "about.get":
        used = sum(x["size"] for x in files.values() if x["owner"] == me)
        out({"data": {"user": {"emailAddress": me, "permissionId": pid_of(me)},
                      "storageQuota": {"limit": str(s["limits"][me]), "usage": str(used), "usageInDrive": str(used), "usageInDriveTrash": "0"}}})
    if action == "files.list":
        mine = [k for k, x in files.items() if x["owner"] == me and not x.get("trashed")]
        if f["param"].get("corpora") == "allDrives" and knows and f["param"].get("includeItemsFromAllDrives") == "true":
            mine += [k for k, x in files.items() if x.get("drive") and me in drives[x["drive"]]["members"]]
        q = f["param"].get("q", "")
        import re
        for key, val in re.findall(r"appProperties has \{ key='([^']*)' and value='([^']*)' \}", q):
            mine = [k for k in mine if files[k].get("app", {}).get(key) == val]
        start = int(f["param"].get("pageToken", "0"))
        size = int(f["param"].get("pageSize", "1000"))
        cap = int(os.environ.get("FAKE_MAX_PAGE", "0"))
        if cap and size > cap:
            # like swy at max_response_bytes: a cut list, flagged in a header
            out({"status_code": 200, "headers": {"X-Swytchcode-Truncated": "true"}, "data": {"files": []}})
        # Tiny pages exercise paging; FAKE_REAL_PAGES=1 pages like Drive (pageSize, at most 1000)
        # so call counts match a real account.
        step = min(size, 1000) if os.environ.get("FAKE_REAL_PAGES") else 2
        page = mine[start:start + step]
        def access(x, depth=0):
            # Everyone who can open the file, from its own shares and those of its folders.
            got = {}
            for p in x["parents"]:
                if p in files and depth < 100:
                    got.update({(a["type"], a.get("emailAddress") or a.get("domain")): a for a in access(files[p], depth + 1)})
            own = [{"type": "user", "role": "owner", "emailAddress": x["owner"]}, *x.get("access", [])]
            got.update({(a["type"], a.get("emailAddress") or a.get("domain")): a for a in own})
            return list(got.values())
        people = (lambda x: {"permissions": access(x)}) if "permissions(" in f["param"].get("fields", "") else (lambda x: {})
        def ids(x, depth=0):
            # The owner, the file's own shares and those of the folders it sits in.
            got = {*([pid_of(x["owner"])] if x["owner"] else []), *x["perms"]}
            return got.union(*(ids(files[p], depth + 1) for p in x["parents"] if p in files and depth < 100))
        # FAKE_NO_PERMISSION_IDS=1: a listing that does not say who can open a file.
        who = (lambda x: {}) if os.environ.get("FAKE_NO_PERMISSION_IDS") else (lambda x: {"permissionIds": sorted(ids(x))})
        res = {"files": [{**who(files[k]), **people(files[k]), "id": k, "name": files[k]["name"], "mimeType": files[k]["mime"], "parents": files[k]["parents"],
                          "quotaBytesUsed": str(files[k]["size"]), "md5Checksum": files[k]["md5"], "ownedByMe": files[k]["owner"] == me, "trashed": False,
                          **({"driveId": files[k]["drive"], "quotaBytesUsed": "0", "size": str(files[k]["size"])} if files[k].get("drive") else {}),
                          "capabilities": {"canCopy": True}, "appProperties": files[k].get("app", {}),
                          "modifiedTime": files[k].get("modified", "2026-01-01T00:00:00Z"),
                          **{key: files[k][key] for key in ("description", "starred", "shortcutDetails") if files[k].get(key)}} for k in page]}
        if start + step < len(mine):
            res["nextPageToken"] = str(start + step)
        limit = int(os.environ.get("FAKE_MAX_BYTES", "0"))
        if not limit and os.environ.get("FAKE_REAL_PAGES"):
            mf = os.path.join(".swytchcode", "integrations", "manifest.json")
            m = json.load(open(mf)) if os.path.exists(mf) else {}
            limit = min([v.get("execution_policy", {}).get("max_response_bytes", 102400) for k, v in m.items() if k.startswith("google-drive")] or [102400])
        if limit and len(json.dumps(res, ensure_ascii=False).encode()) > limit:
            # like swy's max_response_bytes (100 KB by default): the answer is cut and flagged
            out({"status_code": 200, "headers": {"X-Swytchcode-Truncated": "true"}, "data": {"files": []}})
        out({"status_code": 200, "data": res})
    if action == "files.create":
        k = f"n{len(files)}"
        files[k] = {"name": body["name"], "mime": body["mimeType"], "parents": body.get("parents", ["rootB"]), "size": 0,
                    "md5": None, "owner": me, "perms": {}, "pending": None, "app": body.get("appProperties", {}), **extras(body)}
        save(s)
        s["creates"] = s.get("creates", 0) + 1
        save(s)
        lose = int(os.environ.get("FAKE_LOSE_CREATE_REPLY_EVERY", "0"))
        if lose and s["creates"] % lose == 0:
            print("connection reset after the request was sent", file=sys.stderr)
            sys.exit(1)  # the folder exists, the caller never hears about it
        out({"data": {"id": k}})
    if action == "permissions.create":
        x = files[fid]
        if x["owner"] != me and not x.get("drive"):
            out({"message": "forbidden"}, 4)
        def listed(name):
            at = os.path.join(lists, name)
            return open(at).read().split() if os.path.exists(at) else []
        if t == "swytchdrive-dest" and body.get("emailAddress", "").lower() in listed("share_people.txt") and body.get("type") in ("user", "group"):
            # B gives a person access to its copy (F-212). Mail only to those on share_emails.txt.
            mail = f["param"].get("sendNotificationEmail") == "true" and body["emailAddress"].lower() in listed("share_emails.txt")
            if body["emailAddress"] in os.environ.get("FAKE_REFUSE_SHARE", "").split(","):
                out({"status_code": 400, "message": "invalidSharingRequest"}, 4)
            x.setdefault("access", []).append({"type": body["type"], "role": body["role"], "emailAddress": body["emailAddress"], "mail": mail})
            save(s)
            out({"data": {"id": pid_of(body["emailAddress"])}})
        if body.get("type") != "user":
            out({"message": "Public sharing is not part of a move"}, 6)
        allowed = open(s["dest_list"]).read().split()
        if body.get("emailAddress", "").lower() not in allowed:
            out({"message": "Files can only be shared with the destination account"}, 6)
        pid = pid_of(body["emailAddress"])
        x["perms"][pid] = body["emailAddress"]
        s["shares"] = s.get("shares", 0) + 1
        s["offers"] = s.get("offers", 0) + int(bool(body.get("pendingOwner")))
        drop = int(os.environ.get("FAKE_DROP_OFFER_EVERY", "0"))
        if body.get("pendingOwner") and not (drop and s["offers"] % drop == 0):
            x["pending"] = body["emailAddress"]  # else: shared, but the offer is withdrawn at once
        save(s)
        out({"data": {"id": pid}})
    if action == "permissions.list":
        x = files[fid]
        s["perm_lists"] = s.get("perm_lists", 0) + 1
        save(s)
        def people(x):
            return {x["owner"], *x["perms"].values()}.union(*(people(files[p]) for p in x["parents"] if p in files))
        out({"data": {"permissions": [{"emailAddress": e} for e in sorted(people(x))]}})
    if action == "permissions.delete":
        # sd-revoke-only-our-shares: only in A, only on plan files (checked above), only a
        # permission id the move put on lists/revoke_permissions.txt.
        revoke = os.path.join(lists, "revoke_permissions.txt")
        ours = open(revoke).read().split() if os.path.exists(revoke) else []
        if t != "swytchdrive-source" or f["input"].get("permissionId") not in ours:
            out({"message": "Only the read access this move gave B can be taken back"}, 6)
        x = files[fid]
        if f["input"]["permissionId"] not in x["perms"]:
            out({"status_code": 404, "message": "Permission not found"}, 4)
        x["perms"].pop(f["input"]["permissionId"])
        s["unshares"] = s.get("unshares", 0) + 1
        save(s)
        print("")  # Google answers 204 No Content
        sys.exit(0)
    if action == "permissions.update":
        x = files[fid]
        if f["param"].get("transferOwnership") == "true" and x["pending"] == me and x["perms"].get(f["input"]["permissionId"]) == me:
            old = x["owner"]
            x["owner"], x["pending"] = me, None
            x["perms"] = {"p-old": old}
            save(s)
            out({"data": {"id": f["input"]["permissionId"]}})
        out({"status_code": 403, "message": "not pending owner"}, 4)
    if action == "files.update":
        x = files[fid]
        if not can_see(x):
            out({"message": "not found"}, 4)
        if body.get("trashed") is True:
            x["trashed"] = True
            s["trash_calls"] = s.get("trash_calls", 0) + 1
            save(s)
            lose = int(os.environ.get("FAKE_LOSE_TRASH_REPLY_EVERY", "0"))
            if lose and s["trash_calls"] % lose == 0:
                print("connection reset after the request was sent", file=sys.stderr)
                sys.exit(1)  # trashed, the caller never hears about it
            out({"data": {"id": fid, "trashed": True}})
        if "addParents" in f["param"]:
            x["parents"] = [f["param"]["addParents"]]
        x.update(extras(body))
        x.setdefault("app", {}).update(body.get("appProperties", {}))
        save(s)
        out({"data": {"id": fid}})
    if action == "files.copy":
        x = files[fid]
        if fid in os.environ.get("FAKE_FAIL_COPY", "").split(","):
            out({"status_code": 400, "message": "This file cannot be copied"}, 4)
        if not can_see(x):
            out({"status_code": 404, "message": "not found"}, 4)
        # Drive passes a new folder share down to its files after a moment: the first N copies
        # that only reach the file through a folder answer 404 (FAKE_SHARE_LAG=N).
        lag = int(os.environ.get("FAKE_SHARE_LAG", "0"))
        if me not in x["perms"].values() and x["owner"] != me and s.get("lagged", 0) < lag:
            s["lagged"] = s.get("lagged", 0) + 1
            save(s)
            out({"status_code": 404, "message": "not found"}, 4)
        k = f"c{len(files)}"
        files[k] = dict(x, name=body["name"], parents=body["parents"], owner=me, perms={}, access=[], pending=None,
                        app=body.get("appProperties", {}))
        # Like Drive: a copy gets a new date and no star unless the call says otherwise, and a
        # Google file loses its description.
        files[k].update({"modified": "2026-12-31T00:00:00Z", "starred": False})
        if x["md5"] is None:
            files[k].pop("description", None)
        files[k].update(extras(body))
        if fid in os.environ.get("FAKE_BAD_COPY", "").split(",") and fid not in s.setdefault("damaged", []):
            s["damaged"].append(fid)
            files[k]["md5"] = "damaged"
        save(s)
        lose = int(os.environ.get("FAKE_LOSE_COPY_REPLY_EVERY", "0"))
        if lose and s["calls"] % lose == 0:
            print("connection reset after the request was sent", file=sys.stderr)
            sys.exit(1)  # the copy happened, the caller never hears about it
        out({"data": {"id": k}})
    if action == "files.get":
        s["gets"] = s.get("gets", 0) + 1
        save(s)
        x = files[fid]
        out({"data": {"id": fid, "name": x["name"], "mimeType": x["mime"], "md5Checksum": x["md5"], "ownedByMe": x["owner"] == me, "parents": x["parents"], "trashed": bool(x.get("trashed"))}})
    out({"message": f"unknown tool {tool}"}, 1)


def gmail(s, action, f, tenant, me):
    """A tiny Gmail: messages {id: {raw, labels, msgid}} and user labels {id: name} per mailbox."""
    box = s.setdefault("mail", {}).setdefault(me, {"messages": {}, "labels": {}})
    # sd-mail-source-is-read-only
    if tenant == "swytchdrive-source" and action in ("messages.import", "labels.create"):
        out({"message": "Mailbox A is read-only during a move"}, 6)
    if action == "getProfile":
        out({"data": {"emailAddress": me, "messagesTotal": len(box["messages"])}})
    if action == "messages.list":
        q = f["param"].get("q", "")
        ids = [k for k, m in box["messages"].items() if not {"SPAM", "TRASH"} & set(m["labels"])]
        if q.startswith("rfc822msgid:"):
            ids = [k for k in ids if box["messages"][k]["msgid"] == q.split(":", 1)[1]]
        start = int(f["param"].get("pageToken", "0"))
        page = ids[start:start + 2]
        res = {"messages": [{"id": k} for k in page]}
        if start + 2 < len(ids):
            res["nextPageToken"] = str(start + 2)
        out({"data": res})
    if action == "messages.get":
        m = box["messages"].get(f["input"]["id"])
        if not m:
            out({"status_code": 404, "message": "Not Found"}, 4)
        res = {"id": f["input"]["id"], "raw": m["raw"], "labelIds": m["labels"]}
        # like swy's max_response_bytes: 100 KB unless the manifest says otherwise, 0 is no limit
        mf = os.path.join(".swytchcode", "integrations", "manifest.json")
        entries = json.load(open(mf)) if os.path.exists(mf) else {}
        limit = min([v.get("execution_policy", {}).get("max_response_bytes", 102400) for k, v in entries.items() if k.startswith("gmail")] or [102400])
        if limit > 0 and len(json.dumps(res)) > limit:
            out({"status_code": 200, "headers": {"X-Swytchcode-Truncated": "true"}, "data": {}})
        out({"data": res})
    if action == "labels.list":
        out({"data": {"labels": [{"id": k, "name": v, "type": "user"} for k, v in box["labels"].items()] +
                      [{"id": "INBOX", "name": "INBOX", "type": "system"}]}})
    if action == "labels.create":
        k = f"L{len(box['labels']) + 1}"
        box["labels"][k] = f["body"]["name"]
        save(s)
        out({"data": {"id": k}})
    if action == "messages.import":
        import base64, re
        raw = f["body"]["raw"]
        head = base64.urlsafe_b64decode(raw + "=" * (-len(raw) % 4)).decode(errors="replace")
        mid = re.search(r"(?im)^message-id:\s*<([^>]+)>", head)
        k = f"m{len(box['messages']) + 1}"
        box["messages"][k] = {"raw": raw, "labels": f["body"].get("labelIds", []), "msgid": mid.group(1) if mid else None}
        s["imports"] = s.get("imports", 0) + 1
        save(s)
        lose = int(os.environ.get("FAKE_LOSE_IMPORT_REPLY_EVERY", "0"))
        if lose and s["imports"] % lose == 0:
            print("connection reset after the request was sent", file=sys.stderr)
            sys.exit(1)
        out({"data": {"id": k}})
    out({"message": f"unknown gmail tool {action}"}, 1)


main()
