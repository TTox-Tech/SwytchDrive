#!/usr/bin/env python3
"""UX-9: the window's sentences live in app/ui/js/strings.js.

Checks, with the standard library only:
1. every t("key") / plural("key") / data-t* key used in the UI exists in strings.js, and
   every key in strings.js is used (plural keys count through their ".one"/".other" forms);
2. no file has more inline sentences than tests/ui_strings_baseline.json allows, so screens
   that have not moved yet can only shrink. `--update` lowers the baseline after a move and
   refuses to raise it.
"""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
UI = ROOT / "app" / "ui"
BASELINE = ROOT / "tests" / "ui_strings_baseline.json"

# A sentence: a quoted or backtick string that starts with a capital letter and has a space
# and a lower-case letter. Catches "Move finished" and `About ${m} min left`, skips "GET",
# CSS selectors, ids and single words.
SENTENCE = re.compile(r'"([A-Z][^"\n]*\s[^"\n]*[a-z][^"\n]*)"|`([A-Z][^`]*\s[^`]*[a-z][^`]*)`')
USE = re.compile(r'\b(t|plural)\(\s*["`]([\w.]+)["`]')
DYNAMIC = re.compile(r'\bt\(\s*`([\w.]*)\$\{')
MARKUP = re.compile(r'data-t(?:-label|-title)?="([\w.]+)"')
KEY = re.compile(r'^\s*"([\w.]+)":\s*"', re.M)


def sources():
    for p in sorted((UI / "js").rglob("*.js")):
        if "vendor" not in p.parts and p.name != "strings.js":
            yield p


def count(path):
    text = re.sub(r"^\s*(//|\*|/\*\*).*$", "", path.read_text(), flags=re.M)  # comments aren't shown
    return len(SENTENCE.findall(text))


def main():
    update = "--update" in sys.argv
    keys = set(KEY.findall((UI / "js" / "strings.js").read_text()))
    used, prefixes, errors = set(), set(), []
    for p in [*sources(), UI / "index.html"]:
        text = p.read_text()
        for kind, key in USE.findall(text):
            if kind == "plural":
                found = {k for k in keys if k.startswith(key + ".")}
                if not found:
                    errors.append(f"{p.relative_to(ROOT)}: plural key {key} has no forms in strings.js")
                used |= found
            else:
                used.add(key)
        prefixes |= set(DYNAMIC.findall(text))
        used |= set(MARKUP.findall(text))
        # A key passed through a variable or a ternary still appears as a quoted literal.
        used |= {k for k in keys if f'"{k}"' in text}
    for key in sorted(used - keys):
        errors.append(f"missing in strings.js: {key}")
    unused = {k for k in keys - used if not any(k.startswith(pre) for pre in prefixes)}
    for key in sorted(unused):
        errors.append(f"unused in strings.js: {key}")

    counts = {p.relative_to(UI).as_posix(): count(p) for p in sources()}
    base = json.loads(BASELINE.read_text()) if BASELINE.exists() else {}
    if update:
        raised = {f: n for f, n in counts.items() if n > base.get(f, n)}
        if raised and base:
            errors.append(f"--update would raise the baseline: {raised}")
        else:
            BASELINE.write_text(json.dumps({f: n for f, n in counts.items() if n}, indent=1, sort_keys=True) + "\n")
    else:
        for f, n in counts.items():
            if n > base.get(f, 0):
                errors.append(f"{f}: {n} inline sentences, baseline {base.get(f, 0)}. Put new text in strings.js.")
    for e in errors:
        print(e, file=sys.stderr)
    if errors:
        return 1
    print(f"ui strings: {len(keys)} in strings.js, {sum(counts.values())} still inline in {sum(1 for n in counts.values() if n)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
