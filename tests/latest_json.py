#!/usr/bin/env python3
"""latest.json lists only installers signed with our key for this version (scripts/latest_json.py)."""
import base64, pathlib, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from latest_json import latest

data = ROOT / "app/src-tauri/testdata"
key, signature = (data / "update.pub").read_text().strip(), (data / "update.AppImage.sig").read_text()
other = base64.b64encode(b"untrusted comment: other\n" + base64.b64encode(b"Ed" + bytes(40))).decode()

with tempfile.TemporaryDirectory() as tmp:
    art, dist = pathlib.Path(tmp, "artifacts/swytchdrive-linux-x64"), pathlib.Path(tmp, "dist")
    art.mkdir(parents=True), dist.mkdir()
    for name in ("SwytchDrive_0.2.0_amd64.deb", "SwytchDrive-0.2.0-1.x86_64.rpm", "SwytchDrive_0.2.0_aarch64.AppImage", "SwytchDrive_0.2.0_x64-setup.exe"):
        (dist / name).write_text("x")
        (art / (name + ".sig")).write_text(signature)
    (dist / "swytchdrive-v0.2.0-linux-x64").write_text("the CLI has no updater")
    made = latest("v0.2.0", art.parent, dist, "- One", key)
    assert made["version"] == "0.2.0" and made["notes"] == "- One"
    assert sorted(made["platforms"]) == ["linux-aarch64-appimage", "linux-x86_64-deb", "linux-x86_64-rpm", "windows-x86_64-nsis"], made
    assert made["platforms"]["linux-x86_64-deb"]["url"].endswith("/releases/download/v0.2.0/SwytchDrive_0.2.0_amd64.deb")

    def refused(why, tag="v0.2.0", pub=key):
        try:
            latest(tag, art.parent, dist, "", pub)
        except AssertionError as e:
            assert why in str(e), e
        else:
            raise SystemExit(f"FAIL: accepted although {why}")

    refused("is not for v0.3.0", tag="v0.3.0")
    refused("another key", pub=other)
    (art / "SwytchDrive_0.2.0_amd64.deb.sig").unlink()
    refused("has no signature")
print("PASS latest.json: every installer signed with our key for this version, or no release")
