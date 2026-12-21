// Desktop notifications from the webview's own Notification API (no plugin): a move finished,
// stopped, or needs an approval. Only counts, never file names. Silent while the window has focus.
import { listen } from "./ui.js";

const supported = () => "Notification" in window;

/** Ask once, from a click that starts a move (browsers only ask from a user gesture). */
export function askToNotify() {
  if (supported() && Notification.permission === "default") Promise.resolve(Notification.requestPermission()).catch(() => {});
}

export function notify(title, body) {
  if (!supported() || Notification.permission !== "granted" || document.hasFocus()) return false;
  try { new Notification(title, { body, tag: "swytchdrive-move" }); return true; } catch { return false; }
}

let held = 0;
listen("progress", ({ payload: p }) => {
  if (p.waiting > held) notify("Approval needed", `${p.waiting} item${p.waiting === 1 ? "" : "s"} held for your approval.`);
  held = p.waiting;
});
listen("finished", ({ payload }) => {
  const p = payload.progress;
  held = 0;
  if (p.total && p.done === p.total) notify("Move finished", `${p.done} of ${p.total} items. Verify the results.`);
  else notify("Move paused", `${p.done} of ${p.total} items done${p.failed ? `, ${p.failed} failed` : ""}. The checkpoint is saved.`);
});
listen("paused-until", () => { held = 0; notify("Move paused", "Google's daily copy limit. It starts again by itself while SwytchDrive is open."); });
listen("failed", () => { held = 0; notify("Move stopped", "Open SwytchDrive to see why. Nothing in A was changed."); });
