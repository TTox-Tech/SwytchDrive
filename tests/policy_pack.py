"""Exercise one rule pack in both list states, using only swy init and policy validate."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

root = Path(__file__).resolve().parents[1] / "policies"
binary = Path(sys.argv[1]).resolve(strict=True)
pack = json.loads((root / "policies.json").read_text())
fixtures = root / "fixtures"
cases = json.loads((fixtures / "cases.json").read_text())
rules = {r["id"]: r for r in pack["policies"]}


def validate(label, minimum):
    policy.write_text(json.dumps(pack))
    result = run("policy", "validate")
    count = sum(len(r.get("tests", [])) for r in rules.values())
    if count < minimum or f" {count} test(s) passed" not in result:
        sys.exit(f"{label}: expected at least {minimum} tests and exactly {count} executions")
    if "is not an input of the target" in result:
        sys.exit(result)
    print(f"{label}: {count} tests passed")


with TemporaryDirectory() as home:
    project = Path(home) / "project"
    project.mkdir()
    config = project / ".swytchcode"
    policy = config / "integrations/policies.json"
    lists = policy.parent / "lists"

    def run(*args):
        result = subprocess.run([binary, *args], cwd=project, text=True, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, env={"HOME": home, "PATH": os.defpath,
                                "SWYTCHCODE_NO_TELEMETRY": "1"}, timeout=30)
        if result.returncode:
            sys.exit(result.stdout)
        return result.stdout

    run("init", "--non-interactive", "--editor=none", "--mode=sandbox")
    if sys.argv[2]:
        # Copy only the Drive method definitions. No project identity, tokens or active lists.
        src = json.loads(Path(sys.argv[2]).read_text())["tools"]
        file = config / "tooling.json"
        sandbox = json.loads(file.read_text())
        # Removing B's read access afterwards (F-158) and the names of shared drives (F-214) are optional; a catalog without it still runs moves.
        optional = {"drive.file.permissions.delete", "drive.drive.list"}
        missing = [n for n in pack["lists"]["drive_methods"] if n not in src and n not in optional]
        if missing:
            sys.exit("Catalog lacks " + ", ".join(missing))
        tools = {name: src[name] for name in pack["lists"]["drive_methods"] if name in src}
        for method, fields in [("drive.file.permissions.create", ["type", "emailAddress"]),
                               ("drive.file.update", ["trashed", "name", "appProperties"])]:
            body = next(i["body"] for i in tools[method]["inputs"] if "body" in i)
            if body["LOCATION"] != "body" or not set(fields) <= body["schema"]["properties"].keys():
                sys.exit(f"Missing guarded Drive body field in {method}")
        sandbox["tools"] = tools
        file.write_text(json.dumps(sandbox))
        print("Using installed Drive input definitions")
    else:
        print("No catalog supplied. Testing rule decisions only.")
    lists.mkdir(parents=True, exist_ok=True)
    for path in fixtures.glob("*.txt"):
        (lists / path.name).touch()
    validate("Shipped pack with empty lists", 26)
    # Each positive fixture must be denied without its runtime authorization.
    for rule, tests in cases.items():
        rules[rule].setdefault("tests", []).extend(dict(tool=t["tool"], args=t["args"], expect="block") for t in tests)
    validate("No authorization", 31)
    for path in fixtures.glob("*.txt"):
        (lists / path.name).write_bytes(path.read_bytes())
    for rule, tests in cases.items():
        rules[rule]["tests"][-len(tests):] = tests
    validate("Synthetic authorizations", 31)
