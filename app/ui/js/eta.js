// Time left for the running move, from the progress events of the last few minutes. One
// estimate for the status panel and Move, so the two never show different numbers.
import { listen } from "./ui.js";

const WINDOW_MS = 10 * 60 * 1000;
let samples = [];

listen("progress", ({ payload: p }) => {
  const now = Date.now();
  // A new run (fewer done than before) starts a new estimate.
  if (samples.length && p.done < samples[samples.length - 1].done) samples = [];
  samples.push({ t: now, done: p.done, total: p.total });
  samples = samples.filter(s => now - s.t <= WINDOW_MS);
});
listen("finished", () => { samples = []; });
listen("failed", () => { samples = []; });

/** "About 12 min left", or "" while there is too little to go on. */
export function eta() {
  if (samples.length < 2) return "";
  const a = samples[0], b = samples[samples.length - 1];
  const rate = (b.done - a.done) / ((b.t - a.t) / 1000);
  if (!(rate > 0) || b.t - a.t < 5000) return "";
  const left = (b.total - b.done) / rate;
  if (left < 60) return "Under a minute left";
  if (left < 3600) return `About ${Math.round(left / 60)} min left`;
  const h = Math.floor(left / 3600), m = Math.round((left % 3600) / 60);
  return `About ${h} h ${m} min left`;
}
