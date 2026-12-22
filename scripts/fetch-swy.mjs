// Download the Swytchcode CLI binary for a platform, check it against the sha512 below, and place it
// where Tauri expects its sidecar: app/src-tauri/binaries/swy-<target-triple>[.exe].
// Usage: node scripts/fetch-swy.mjs [linux-x64|win32-x64|linux-arm64|win32-arm64]
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync, copyFileSync, chmodSync, mkdirSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

// Pin: bump deliberately, after reading the changelog. The hashes are kept here, not read from the
// registry with the file, so a changed package can't bring its own hash. To bump, copy
// dist.integrity of all four packages: npm view swytchcode-cli-linux-x64@VERSION dist.integrity
const VERSION = "2.28.5";
const SHA512 = {
  "linux-x64": "F7HLoh8FDPHK5O20Dbdqe6vKwk1NwRmtyxIxOUmESviaI9+sjsl2LMsO+RSYsyP5Chwe30G7wf1XVNYLpH50Zw==",
  "linux-arm64": "mUPUer2O2iz6zFSS2QFIk56R3C+G57Ahhg1pWxyt8pDX0nmCTiARHgspqTWY+kb4xcfzBnfQmpSKHH8C1EFeKg==",
  "win32-x64": "v6okuKC+HudrsS0/5OFb6OhmgdoYS4U7I6rOI30vQqU2S0D3k50Z+P+O/sIKDXLZeC/3/IUr544ODL0TVHnuYA==",
  "win32-arm64": "gDOEP7qUTf4VsWnUDHb1+gt9/gm/sDs4nmF14J0ZcZzbcJ5rytay//KwgnvdDwYIowEMcalY/WnQmidN6T5S2w==",
};
const plat = process.argv[2] ?? `${process.platform}-${process.arch}`;
const triples = {
  "linux-x64": "x86_64-unknown-linux-gnu", "linux-arm64": "aarch64-unknown-linux-gnu",
  "win32-x64": "x86_64-pc-windows-msvc", "win32-arm64": "aarch64-pc-windows-msvc",
};
if (!triples[plat]) throw new Error(`unsupported platform ${plat}`);
const pkg = `swytchcode-cli-${plat}`;
const url = `https://registry.npmjs.org/${pkg}/-/${pkg}-${VERSION}.tgz`;
const res = await fetch(url);
if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
const tgz = Buffer.from(await res.arrayBuffer());
if (createHash("sha512").update(tgz).digest("base64") !== SHA512[plat]) throw new Error(`integrity mismatch for ${pkg}@${VERSION}`);

const dir = mkdtempSync(join(tmpdir(), "swy-"));
writeFileSync(join(dir, "p.tgz"), tgz);
execFileSync("tar", ["-xzf", "p.tgz"], { cwd: dir });
const win = plat.startsWith("win32");
const bin = readdirSync(join(dir, "package", "bin")).find(f => f.startsWith("swytchcode"));
const outDir = new URL("../app/src-tauri/binaries/", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
mkdirSync(outDir, { recursive: true });
const out = join(outDir, `swy-${triples[plat]}${win ? ".exe" : ""}`);
copyFileSync(join(dir, "package", "bin", bin), out);
if (!win) chmodSync(out, 0o755);
console.log(`${pkg}@${VERSION} verified (sha512) -> ${out}`);
