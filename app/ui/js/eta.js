// Time left for the running move, from the progress events of the last few minutes. One
// estimate for the status panel and Move, so the two never show different numbers.
import { listen } from "./ui.js";
import { t } from "./strings.js";

const WINDOW_MS = 10 * 60 * 1000;
let samples = [];
let changed = 0; // when the done count last moved

listen("progress", ({ payload: p }) => {
  const now = Date.now();
  // A new run (fewer done than before) starts a new estimate.
  if (samples.length && p.done < samples[samples.length - 1].done) samples = [];
  if (!samples.length || p.done !== samples[samples.length - 1].done) changed = now;
  samples.push({ t: now, done: p.done, total: p.total });
  samples = samples.filter(s => now - s.t <= WINDOW_MS);
});
listen("finished", () => { samples = []; changed = 0; });
listen("failed", () => { samples = []; changed = 0; });

/** Items per minute over the recent window, or 0 while there is too little to go on. */
export function speed() {
  if (samples.length < 2) return 0;
  const a = samples[0], b = samples[samples.length - 1];
  const secs = (b.t - a.t) / 1000;
  return secs >= 5 ? ((b.done - a.done) / secs) * 60 : 0;
}

/** Seconds since the done count last moved during this run (0 when it just moved or no run). */
export function stalledFor() {
  return changed ? Math.floor((Date.now() - changed) / 1000) : 0;
}

/** "About 12 min left", or "" while there is too little to go on. */
export function eta() {
  if (samples.length < 2) return "";
  const a = samples[0], b = samples[samples.length - 1];
  const rate = (b.done - a.done) / ((b.t - a.t) / 1000);
  if (!(rate > 0) || b.t - a.t < 5000) return "";
  const left = (b.total - b.done) / rate;
  if (left < 60) return t("eta.underMinute");
  if (left < 3600) return t("eta.minutes", { m: Math.round(left / 60) });
  const h = Math.floor(left / 3600), m = Math.round((left % 3600) / 60);
  return t("eta.hours", { h, m });
}
