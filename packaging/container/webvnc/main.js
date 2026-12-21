// Browser view of the SwytchDrive desktop. Uses only noVNC core.
import RFB from "./core/rfb.js";

const $ = id => document.getElementById(id);
const say = text => { $("status").textContent = text; $("status").hidden = !text; };
let rfb;

$("login").addEventListener("submit", e => {
  e.preventDefault();
  const password = $("password").value;
  $("password").value = "";
  $("login").hidden = true;
  say("Connecting…");
  const ws = (location.protocol === "https:" ? "wss://" : "ws://") + location.host + "/websockify";
  rfb = new RFB($("screen"), ws, { credentials: { password } });
  rfb.scaleViewport = true;
  rfb.resizeSession = true;
  rfb.addEventListener("connect", () => { say(""); rfb.focus(); });
  let reason = "";
  rfb.addEventListener("securityfailure", () => { reason = "Wrong VNC password. Reload to try again."; });
  rfb.addEventListener("credentialsrequired", () => { reason = "Password needed. Reload to try again."; rfb.disconnect(); });
  rfb.addEventListener("disconnect", e => {
    say(reason || (e.detail.clean ? "Disconnected. Reload to connect again." : "Connection lost. Check the SSH tunnel, then reload."));
  });
  // Text copied in the app lands here. A sign-in link opens in a new window: by itself when the
  // browser still counts your click in the app, otherwise from the button.
  rfb.addEventListener("clipboard", e => {
    const text = e.detail.text;
    $("clipText").value = text;
    $("clipLabel").textContent = signIn(text) ? "Sign-in page" : "Copied in the app";
    $("open").hidden = !signIn(text);
    $("clip").hidden = false;
    if (signIn(text) && text !== offered && navigator.userActivation?.isActive) openPage(text);
    offered = text;
  });
});

let offered = "";
// Only the pages SwytchDrive sends you to. Anything else on the clipboard is just text.
function signIn(text) {
  if (!/^https:\/\/[!-~]{1,4080}$/.test(text)) return false;
  let u;
  try { u = new URL(text); } catch { return false; }
  return !u.username && !u.password && !u.port && !u.hash
    && (/^([a-z0-9-]+\.)*swytchcode\.com$/.test(u.hostname) || text === "https://auth.openai.com/codex/device");
}
const openPage = url => window.open(url, "_blank", "noopener,noreferrer,popup,width=1000,height=800");
$("open").addEventListener("click", () => { openPage($("clipText").value); $("clip").hidden = true; });

$("copy").addEventListener("click", async () => {
  $("clipText").select();
  try { await navigator.clipboard.writeText($("clipText").value); }
  catch { say("Press Ctrl+C to copy the selected text."); }
});

// Paste from this computer. noVNC sends Ctrl+V as plain keys, which would paste whatever the
// server last had. Instead let the browser raise its own paste event, hand over that text, then
// press Ctrl+V in the app. The clipboard is read only on this key press, never watched.
let ctrlHeld = false;
const ours = e => rfb && !e.target.closest?.("form, #clip");
for (const type of ["keydown", "keyup"]) window.addEventListener(type, e => {
  ctrlHeld = e.ctrlKey;
  if (type === "keydown" && ours(e) && (e.ctrlKey || e.metaKey) && !e.altKey && e.code === "KeyV") e.stopImmediatePropagation();
}, true);
window.addEventListener("blur", () => { ctrlHeld = false; });
document.addEventListener("paste", e => {
  const text = e.clipboardData.getData("text/plain");
  if (!ours(e) || !text) return;
  e.preventDefault();
  rfb.clipboardPasteFrom(text);
  setTimeout(() => {
    const key = (sym, code, down) => rfb.sendKey(sym, code, down);
    // Cmd+V on a Mac arrives as Super. Let go of it, or the app sees Super+Ctrl+V.
    key(0xffeb, "MetaLeft", false);
    key(0xffec, "MetaRight", false);
    // Keep a Ctrl that is still held down, so Ctrl+V then Ctrl+A works.
    const held = ctrlHeld;
    if (!held) key(0xffe3, "ControlLeft", true);
    key(0x76, "KeyV", true);
    key(0x76, "KeyV", false);
    if (!held) key(0xffe3, "ControlLeft", false);
  }, 60);
});
