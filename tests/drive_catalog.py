"""Read the locally installed Drive catalog without enabling or calling any tools."""
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
ROUTES = {
    "drive.about.list": ("GET", "/about"),
    "drive.file.list": ("GET", "/files"),
    "drive.file.get": ("GET", "/files/{fileId}"),
    "drive.file.create": ("POST", "/files"),
    "drive.file.copy.create": ("POST", "/files/{fileId}/copy"),
    "drive.file.update": ("PATCH", "/files/{fileId}"),
    "drive.file.permissions.create": ("POST", "/files/{fileId}/permissions"),
    "drive.file.permissions.get": ("GET", "/files/{fileId}/permissions"),
    "drive.file.permissions.update": ("PATCH", "/files/{fileId}/permissions/{permissionId}"),
    "drive.file.permissions.delete": ("DELETE", "/files/{fileId}/permissions/{permissionId}"),
    "drive.drive.list": ("GET", "/drives"),
}


def check(listing):
    actual = {}
    for line in listing.splitlines():
        fields = line.split()
        if len(fields) >= 4 and fields[1] in ROUTES:
            actual.setdefault(fields[1], set()).add(tuple(fields[2:4]))
    return [key for key, route in ROUTES.items() if actual.get(key) != {route}]


if __name__ == "__main__":
    pack = json.loads((ROOT / "policies/policies.json").read_text())
    if pack["lists"]["drive_methods"] != list(ROUTES):
        sys.exit("Drive allowlist differs from the expected catalog.")
    home = Path.home()
    data = Path(os.getenv("XDG_DATA_HOME") or home / ".local/share") / "swytchdrive"
    project = Path(os.getenv("SWYTCHDRIVE_HOME") or data) / "swy-project"
    binary = os.getenv("SWYTCHDRIVE_SWY") or ROOT / "app/src-tauri/binaries/swy-x86_64-unknown-linux-gnu"
    if not (project / ".swytchcode/tooling.json").is_file():
        sys.exit("Missing SwytchDrive project. Check SWYTCHDRIVE_HOME.")
    result = subprocess.run([binary, "list", "methods"], cwd=project, capture_output=True,
                            text=True, env=dict(os.environ, SWYTCHCODE_NO_TELEMETRY="1"))
    if result.returncode:
        sys.exit("Could not list local methods.")
    missing = check(result.stdout)
    if missing:
        sys.exit("Missing or mismatched Drive routes: " + ", ".join(missing))
    print(f"Drive catalog OK ({len(ROUTES)}/{len(ROUTES)}). No methods executed.")
