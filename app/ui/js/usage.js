// Swytchcode calls this month against the plan's limit (F-189): one small indicator, shown once
// on each screen that spends calls: a circle that fills up. A click opens the details. Reading it spends no call.
import { invoke } from "./vendor/tauri/core.js";
import { el, n, listen } from "./ui.js";
import { t, plural } from "./strings.js";

const NEAR = 80;  // percent
let now = null, asked = 0, timer = 0;
const painters = new Set();

/** Read it again. Asked for often, so at most every 3 seconds, with a last read after a burst. */
export function readUsage() {
  const wait = asked + 3000 - Date.now();
  if (wait > 0) { timer ||= setTimeout(() => { timer = 0; readUsage(); }, wait); return Promise.resolve(now); }
  asked = Date.now();
  // Not through ui.js: this is not something the person did, so it stays out of the activity list.
  return invoke("swytchcode_usage").catch(() => null).then(m => {
    if (m) { now = m; for (const p of [...painters]) p(); }
    return now;
  });
}
for (const name of ["progress", "finished", "mail-progress", "mail-finished", "objects-progress", "objects-finished", "objects-failed", "agent-files"]) listen(name, () => { if (painters.size) readUsage(); });
listen("chat-live", ({ payload }) => { if (payload.kind === "tool" && payload.status !== "running") readUsage(); });

const share = m => !m.limit ? null : m.reached ? 100 : Math.min(100, Math.floor(m.used / m.limit * 100));
const left = m => m.reached ? 0 : Math.max(0, m.limit - m.used);
const day = (month, add) => new Date(Date.UTC(+month.slice(0, 4), +month.slice(5) - 1 + add, 1));
const named = (at, how) => at.toLocaleDateString("en-GB", { timeZone: "UTC", ...how });
export const usageOf = m => m.limit ? t("usage.of", { used: n(m.used), limit: n(m.limit) }) : plural("usage.calls", m.used, { n: n(m.used) });
export const usageNote = m => [m.plan ? t("usage.plan", { plan: m.plan }) : "", m.limit ? t("usage.here", { n: n(m.here) }) : t("usage.noLimit"),
  t("usage.restarts", { day: named(day(m.month, 1), { day: "numeric", month: "long" }) })].filter(Boolean).join(" ");
/** Calls left this month. Null when the plan's limit is not known. */
export const callsLeft = async () => { const m = await readUsage(); return m?.limit ? left(m) : null; };

function ring(pct) {
  const svg = (tag, a, ...kids) => { const s = document.createElementNS("http://www.w3.org/2000/svg", tag); for (const [k, v] of Object.entries(a)) s.setAttribute(k, v); s.append(...kids); return s; };
  const c = { cx: 8, cy: 8, r: 6, fill: "none", "stroke-width": 2.5, pathLength: 100 };
  return svg("svg", { width: 16, height: 16, viewBox: "0 0 16 16", "aria-hidden": "true" },
    svg("circle", { ...c, class: "rest" }), svg("circle", { ...c, class: "used", "stroke-dasharray": `${pct} 100`, transform: "rotate(-90 8 8)" }));
}

let ids = 0;
/** The indicator. `log` false on the page that already is the list of calls. */
export function usageMeter({ log = true } = {}) {
  const box = el("div", { className: "usage", hidden: true });
  const pop = el("div", { className: "usagepop", id: `usage-${++ids}`, role: "dialog", ariaLabel: t("usage.title") });
  pop.popover = "auto";
  const btn = el("button", { type: "button", className: "flat" });
  btn.popoverTargetElement = pop;
  pop.addEventListener("beforetoggle", ev => {
    if (ev.newState !== "open") return;
    // Open to the side with room, lined up with the indicator.
    const r = btn.getBoundingClientRect(), up = r.top > innerHeight / 2;
    Object.assign(pop.style, { top: up ? "auto" : `${r.bottom + 6}px`, bottom: up ? `${innerHeight - r.top + 6}px` : "auto", right: `${Math.max(12, innerWidth - r.right)}px` });
    readUsage();
  });
  const paint = () => {
    if (!now) return;
    const pct = share(now), state = pct === null ? "" : pct >= 100 ? "full" : pct >= NEAR ? "near" : "";
    const short = pct === null ? usageOf(now) : `${pct}%`;
    box.hidden = false;
    box.dataset.state = state;
    btn.replaceChildren(ring(pct ?? 0));
    btn.title = t("usage.short", { value: short });
    btn.setAttribute("aria-label", t("usage.label", { value: pct === null ? short : `${short}, ${usageOf(now)}` }));
    const parts = now.used_for ?? [];
    pop.replaceChildren(el("div", { className: "usagehead" }, el("strong", {}, t("usage.title")), el("span", { className: "quiet" }, named(day(now.month, 0), { month: "long" }))),
      el("p", { className: "num" }, usageOf(now), pct === null ? "" : el("span", { className: "quiet" }, ` ${t("usage.left", { n: n(left(now)) })}`)),
      pct === null ? "" : el("div", { className: "track", ariaHidden: "true" }, el("div", { className: "fill", style: `width:${pct}%` })),
      state ? el("p", { className: state === "full" ? "bad" : "warn" }, t(state === "full" ? "usage.full" : "usage.near")) : "",
      parts.length ? el("dl", { className: "compact", ariaLabel: t("usage.for") }, ...parts.map(([what, count]) => el("div", {}, el("dt", {}, t(`usage.for.${what}`)), el("dd", { className: "num" }, n(count))))) : "",
      el("p", { className: "quiet small" }, usageNote(now)), now.limit ? el("p", { className: "quiet small" }, t("usage.daily")) : "",
      log ? el("button", { type: "button", className: "flat link", "data-go": "calls" }, t("usage.log")) : "");
  };
  // Kept while on the page. A screen that is gone drops out at the next change.
  let shown = false;
  const tracked = () => { if (box.isConnected) shown = true; else if (shown) return painters.delete(tracked); paint(); };
  painters.add(tracked);
  box.append(btn, pop);
  paint();
  readUsage();
  return box;
}
