# Hermes dependency overrides for the desktop image

`pyproject.toml` is Hermes v0.21.5's own file with three changes: its exact pins for Pillow,
PyJWT, certifi, mcp, httpx2, aiohttp and brotlicffi are raised to the versions in the lock, and a
line at the top of `[tool.uv] override-dependencies` raises 13 Python packages (also transitive) to versions without known
advisories (filelock, PyJWT, aiohttp, anyio, brotlicffi, certifi, httpcore2, httpx2, mcp,
msgpack, pillow, tornado, urllib3). filelock's fixed release is newer than Hermes'
14-day `exclude-newer` window, so it is also listed under `[tool.uv.exclude-newer-package]`.
`uv.lock` is the lock uv produced from it, with hashes.

The image build checks that the upstream `pyproject.toml` still has sha256
`6f969b9fdff95e7269ec808361e3ae8be5357036e6257e53a3306878cf8c41dd` before swapping these in,
so a different Hermes release fails loudly instead of mixing files.

To refresh: check out the new Hermes tag, add the overrides again, run
`uv lock --python 3.13`, copy both files here and update the sha256 in the Containerfile.
Then run `hermes mcp test swytchdrive` against the app's tool server.
