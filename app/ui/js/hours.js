// When a move may run: a start time, hours of the day, all day at weekends, and a speed limit for
// storage copies. The window does the waiting, so it has to stay open; what waits is kept on this
// computer and goes on after a restart. Only a plan the person already started ever waits here.
import { quiet, listen } from "./ui.js";
import { S } from "./state.js";
import { notify } from "./notify.js";
import { t } from "./strings.js";

const read = (key, fallback) => { try { return JSON.parse(localStorage.getItem(key)) ?? fallback; } catch { return fallback; } };
const write = (key, v) => v === null ? localStorage.removeItem(key) : localStorage.setItem(key, JSON.stringify(v));

export const NONE = { start: null, from: "", to: "", weekends: false, mb: 0 };
export const H = { ...NONE, ...read("run-hours", {}) };
/** { kind: "drive" | "storage", plan, held }: a started plan that waits for its time, or runs in it. */
export let armed = read("run-armed", null);

export const saveHours = v => { Object.assign(H, NONE, v); write("run-hours", H); };
export const arm = v => { armed = v; write("run-armed", v); };
export const disarm = () => arm(null);
export const limited = () => !!(H.from && H.to && H.from !== H.to);
export const isSet = () => limited() || H.start > Date.now() || !!H.mb;

const minutes = s => Number(s.slice(0, 2)) * 60 + Number(s.slice(3, 5));
/** May it run at this moment? Hours that end before they start go over midnight. */
export function allowed(at = new Date(), h = H) {
  if (h.start && at.getTime() < h.start) return false;
  if (!(h.from && h.to && h.from !== h.to)) return true;
  if (h.weekends && [0, 6].includes(at.getDay())) return true;
  const now = at.getHours() * 60 + at.getMinutes(), a = minutes(h.from), b = minutes(h.to);
  return a < b ? now >= a && now < b : now >= a || now < b;
}
/** The next moment it may run, to the minute. */
export function nextStart(from = new Date(), h = H) {
  const at = new Date(Math.max(from.getTime(), h.start ?? 0));
  if (at.getTime() > from.getTime() && allowed(at, h)) return at;
  if (allowed(at, h)) return at;
  at.setSeconds(0, 0);
  for (let i = 0; i < 8 * 1440; i++) { at.setMinutes(at.getMinutes() + 1); if (allowed(at, h)) return at; }
  return null;
}
export const clock = at => {
  const d = new Date(at), today = d.toDateString() === new Date().toDateString();
  return d.toLocaleString([], { hour: "2-digit", minute: "2-digit", hourCycle: "h23", ...(today ? {} : { weekday: "short", day: "numeric", month: "short" }) });
};
/** One line for Plan: what is set. */
export const inWords = () => [H.start && H.start > Date.now() ? t("hours.starts", { at: clock(H.start) }) : "",
  limited() ? t(H.weekends ? "hours.betweenWeekends" : "hours.between", { from: H.from, to: H.to }) : "", H.mb ? t("hours.speed", { n: H.mb }) : ""].filter(Boolean).join(" ");

let starters = {};
/** Move and Storage say how each kind starts and pauses. */
export const onTime = (kind, fn) => { starters[kind] = fn; };

/** When what waits goes on: at the end of Google's daily limit or in the next allowed hour. */
export const nextRun = () => nextStart(new Date(Math.max(Date.now(), armed?.until ?? 0)));

/** Started or resumed by hand. Outside the hours that is a yes for now, so they don't pause it again. */
export const byHand = (kind, plan) => allowed() ? arm({ kind, plan, held: false }) : disarm();

/** Start it now, or keep it for its time. Resolves to true when it runs. */
export async function begin(kind, plan, run) {
  if (allowed()) { await run(); arm({ kind, plan, held: false }); return true; }
  arm({ kind, plan, held: true });
  return false;
}

let busy = false;
export async function tick() {
  // Not before the window is past sign-in and first run.
  if (!armed || busy || document.getElementById("app")?.classList.contains("gate")) return;
  busy = true;
  try {
    if (S.running && !armed.held && !allowed()) {
      arm({ ...armed, held: true });
      await quiet("stop_move");
    } else if (!S.running && armed.held && !(armed.until > Date.now()) && allowed() && starters[armed.kind]) {
      const { kind, plan } = armed;
      arm({ kind, plan, held: false });
      try { await starters[kind](plan); } catch (e) { disarm(); notify(t("notify.stopped"), t("notify.stoppedBody")); throw e; }
    }
  } catch { /* the screen of that move shows the reason */ } finally { busy = false; }
}
setInterval(tick, 20000);
// Ended by itself: nothing waits any more, unless the hours are what paused it.
listen("finished", ({ payload: { progress: p } }) => { if (armed && (!armed.held || p.done >= p.total)) disarm(); });
listen("objects-finished", () => { if (armed && !armed.held) disarm(); });
for (const name of ["failed", "objects-failed"]) listen(name, () => { if (armed) disarm(); });

// A repeating spec: say once when it is time to look for changes. Nothing starts without a yes.
let told = 0;
export async function checkRepeat() {
  if (S.running) return;
  const at = (await quiet("spec_current").catch(() => null))?.next_run;
  if (at && at !== told && at * 1000 <= Date.now()) { told = at; notify(t("notify.changes"), t("notify.changesBody")); }
}
setInterval(checkRepeat, 5 * 60 * 1000);
