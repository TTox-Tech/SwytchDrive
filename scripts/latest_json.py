#!/usr/bin/env python3
"""Write latest.json, the file installed apps read when the person checks for updates.

latest_json.py <tag> <artifacts> <dist> <notes file>

Every installer in <dist> needs a signature (<installer>.sig, somewhere in <artifacts>) made with
the key in tauri.conf.json for this very version. Without a public key there are no updates, so
nothing is written."""
import base64, json, pathlib, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RELEASES = "https://github.com/swytchcodehq/swytchdrive/releases/download"
KINDS = {".deb": ("linux", "deb"), ".rpm": ("linux", "rpm"), ".AppImage": ("linux", "appimage"), ".msi": ("windows", "msi"), "-setup.exe": ("windows", "nsis")}
CPUS = {"x86_64": ("x86_64", "amd64", "x64"), "aarch64": ("aarch64", "arm64")}


def lines(text):
    """The lines of a minisign key or signature, which Tauri wraps in base64 once more."""
    return base64.b64decode(text).decode().strip().split("\n")


def key_id(line):
    """Two bytes name the algorithm, the next eight the key."""
    return base64.b64decode(line)[2:10]


def latest(tag, artifacts, dist, notes, pubkey):
    key = key_id(lines(pubkey)[1])
    signatures = {p.name: p.read_text().strip() for p in artifacts.rglob("*.sig")}
    platforms = {}
    for f in sorted(dist.iterdir()):
        kind = next((k for end, k in KINDS.items() if f.name.endswith(end)), None)
        if not kind:
            continue
        cpu = next((c for c, names in CPUS.items() if any(n in f.name for n in names)), None)
        assert cpu, f"no CPU in the name {f.name}"
        signature = signatures.get(f.name + ".sig")
        assert signature, f"{f.name} has no signature. Is TAURI_SIGNING_PRIVATE_KEY set?"
        text = lines(signature)
        assert key_id(text[1]) == key, f"{f.name} is signed with another key than the app expects"
        assert f"version:{tag[1:]}" in text[2].split("\t"), f"the signature of {f.name} is not for {tag}: {text[2]}"
        platforms[f"{kind[0]}-{cpu}-{kind[1]}"] = {"signature": signature, "url": f"{RELEASES}/{tag}/{f.name}"}
    assert platforms, "no installers found"
    return {"version": tag[1:], "notes": notes, "platforms": platforms}


if __name__ == "__main__":
    tag, artifacts, dist, notes = sys.argv[1], *map(pathlib.Path, sys.argv[2:5])
    pubkey = json.loads((ROOT / "app/src-tauri/tauri.conf.json").read_text())["plugins"]["updater"]["pubkey"].strip()
    if not pubkey:
        print("No update key in tauri.conf.json: this release has no latest.json, apps are updated by hand.")
        sys.exit(0)
    out = dist / "latest.json"
    out.write_text(json.dumps(latest(tag, artifacts, dist, notes.read_text(), pubkey), indent=2) + "\n")
    print(f"{out}: {len(json.loads(out.read_text())['platforms'])} installers")
