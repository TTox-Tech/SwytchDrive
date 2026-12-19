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
  // Sign-in links copied in the app land here, so they can be opened on this computer.
  rfb.addEventListener("clipboard", e => {
    $("clipText").value = e.detail.text;
    $("clip").hidden = false;
  });
});

$("copy").addEventListener("click", async () => {
  $("clipText").select();
  try { await navigator.clipboard.writeText($("clipText").value); }
  catch { say("Press Ctrl+C to copy the selected text."); }
});
