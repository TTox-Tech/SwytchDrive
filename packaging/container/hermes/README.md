# Hermes dependencies for the desktop image

The desktop image installs Hermes v0.21.5 from its release tag. Its Python dependencies come
from `requirements.txt` here, not from Hermes' own lock: every package is pinned with sha256
hashes and installed with `--require-hashes --no-deps`, then Hermes itself is installed on top
with `--no-deps`. The list holds only what the image runs (the `mcp` and `messaging` extras),
so the dependency scanners see exactly what ships.

The list was made from Hermes' `pyproject.toml` with `overrides.patch` applied. The patch raises
15 packages (also transitive) to versions without known advisories: filelock, multidict,
opentelemetry-api, PyJWT, aiohttp, anyio, brotlicffi, certifi, httpcore2, httpx2, mcp, msgpack, pillow, tornado, urllib3.
Fixed releases newer than Hermes' 14-day `exclude-newer` window are listed under
`[tool.uv.exclude-newer-package]`. `pip check` will report that Hermes asks for older
PyJWT, Pillow and certifi; that is the point of the override.

Pillow and pillow-heif are then taken out of the list by hand. Hermes uses them only to resize
pictures, which this app never sends, and Pillow 13.0.0 has CVE-2026-137940 with no fixed version.
Hermes imports them only when a picture arrives and starts without them.

CI scans this list with OSV on every pull request and every night.

The image build checks that the upstream `pyproject.toml` still has sha256
`6f969b9fdff95e7269ec808361e3ae8be5357036e6257e53a3306878cf8c41dd`, so a different Hermes
release fails loudly instead of running against a list made for another one.

To refresh, in a checkout of the new Hermes tag:

```
git apply /path/to/overrides.patch     # fix it up by hand if the tag moved lines
uv lock --python 3.13
uv export --frozen --no-dev --extra mcp --extra messaging --no-emit-project \
  --format requirements-txt -o requirements.txt
```

Remove the `pillow` and `pillow-heif` entries, copy `requirements.txt` and a fresh `git diff -U0 pyproject.toml > overrides.patch` here, update
the tag, commit and sha256 in the Containerfile, then run `hermes mcp test swytchdrive` against
the app's tool server.
