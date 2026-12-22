// Desktop notifications from the webview's own Notification API (no plugin): a move finished,
// stopped, or needs an approval. Only counts, never file names. Silent while the window has focus.
import { listen } from "./ui.js";
import { t, plural } from "./strings.js";

const supported = () => "Notification" in window;

/** Ask once, from a click that starts a move (browsers only ask from a user gesture). */
export function askToNotify() {
  return supported() && Notification.permission === "default" ? Promise.resolve(Notification.requestPermission()).catch(() => {}) : null;
}

export function notify(title, body) {
  if (!supported() || Notification.permission !== "granted" || document.hasFocus()) return false;
  try { new Notification(title, { body, tag: "swytchdrive-move" }); return true; } catch { return false; }
}

let held = 0;
listen("progress", ({ payload: p }) => {
  if (p.waiting > held) notify(t("notify.approval"), plural("notify.held", p.waiting));
  held = p.waiting;
});
listen("finished", ({ payload }) => {
  const p = payload.progress;
  held = 0;
  if (p.trial_total) notify(t("notify.tried"), t("notify.triedBody"));
  else if (p.total && p.done === p.total) notify(t("notify.finished"), t("notify.finishedBody", p));
  else notify(t("notify.paused"), t(p.failed ? "notify.pausedFailedBody" : "notify.pausedBody", p));
});
listen("paused-until", () => { held = 0; notify(t("notify.paused"), t("notify.dailyLimit")); });
listen("failed", () => { held = 0; notify(t("notify.stopped"), t("notify.stoppedBody")); });
