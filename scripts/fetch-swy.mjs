// Download the Swytchcode CLI binary for a platform, check npm's published sha512, and place it
// where Tauri expects its sidecar: app/src-tauri/binaries/swy-<target-triple>[.exe].
// Usage: node scripts/fetch-swy.mjs [linux-x64|win32-x64|linux-arm64|win32-arm64]
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync, copyFileSync, chmodSync, mkdirSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const VERSION = "2.28.5"; // pin: bump deliberately, after reading the changelog
const plat = process.argv[2] ?? `${process.platform}-${process.arch}`;
const triples = {
  "linux-x64": "x86_64-unknown-linux-gnu", "linux-arm64": "aarch64-unknown-linux-gnu",
  "win32-x64": "x86_64-pc-windows-msvc", "win32-arm64": "aarch64-pc-windows-msvc",
};
if (!triples[plat]) throw new Error(`unsupported platform ${plat}`);
const pkg = `swytchcode-cli-${plat}`;
const meta = await (await fetch(`https://registry.npmjs.org/${pkg}/${VERSION}`)).json();
const tgz = Buffer.from(await (await fetch(meta.dist.tarball)).arrayBuffer());
const [algo, want] = meta.dist.integrity.split("-");
const got = createHash(algo).update(tgz).digest("base64");
if (got !== want) throw new Error(`integrity mismatch for ${pkg}@${VERSION}`);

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
console.log(`${pkg}@${VERSION} verified (${algo}) -> ${out}`);
