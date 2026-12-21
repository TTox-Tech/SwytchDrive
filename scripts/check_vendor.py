#!/usr/bin/env python3
"""Check the JavaScript copied into app/ui/js/vendor and tests/vendor against its pinned source.

Each vendored package folder holds SOURCE (npm name@version) and SHA256SUMS. Without
arguments this checks every file against SHA256SUMS and that nothing unlisted sits in the
folder. With --fetch it also downloads the package from the npm registry (npm checks the
registry's integrity hash) and requires each listed file to match the published file byte
for byte, so a changed copy can't hide behind a matching hash list.
"""
import argparse
import hashlib
import pathlib
import subprocess
import sys
import tarfile
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
VENDORS = [ROOT / "app" / "ui" / "js" / "vendor", ROOT / "tests" / "vendor"]


def sums(folder):
    out = {}
    for line in (folder / "SHA256SUMS").read_text().splitlines():
        if line.strip():
            digest, name = line.split(maxsplit=1)
            out[name.lstrip("*")] = digest
    return out


def check(folder, fetch):
    listed = sums(folder)
    errors = []
    present = {p.relative_to(folder).as_posix() for p in folder.rglob("*") if p.is_file()}
    for extra in sorted(present - set(listed) - {"SHA256SUMS", "SOURCE"}):
        errors.append(f"{extra}: not listed in SHA256SUMS")
    for name, digest in listed.items():
        path = folder / name
        if not path.is_file():
            errors.append(f"{name}: listed but missing")
        elif hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            errors.append(f"{name}: hash differs from SHA256SUMS")
    if fetch and not errors:
        spec = (folder / "SOURCE").read_text().strip()
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run(["npm", "pack", "--silent", "--pack-destination", tmp, spec],
                           check=True, stdout=subprocess.DEVNULL)
            [tgz] = pathlib.Path(tmp).glob("*.tgz")
            with tarfile.open(tgz) as tar:
                published = {m.name.removeprefix("package/"): m for m in tar.getmembers() if m.isfile()}
                for name in listed:
                    member = published.get(name)
                    if member is None:
                        errors.append(f"{name}: not in {spec}")
                    elif tar.extractfile(member).read() != (folder / name).read_bytes():
                        errors.append(f"{name}: differs from {spec}")
    return errors


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--fetch", action="store_true", help="also compare with the package on npm")
    args = ap.parse_args()
    failed = False
    for folder in sorted(p for v in VENDORS for p in v.iterdir() if p.is_dir()):
        errors = check(folder, args.fetch)
        for e in errors:
            print(f"{folder.name}: {e}", file=sys.stderr)
        failed |= bool(errors)
        if not errors:
            print(f"{folder.name}: ok ({len(sums(folder))} files{', matches npm' if args.fetch else ''})")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
