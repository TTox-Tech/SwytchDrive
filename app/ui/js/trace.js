// What the agent did for one reply: its thinking and each step, in the order they happened (F-188).
// Open while it works, folded under the reply afterwards. Text from a model goes in as text only.
import { el } from "./ui.js";
import { t, plural } from "./strings.js";

export const took = ms => ms < 1000 ? t("trace.under") : ms < 60000 ? t("trace.s", { s: Math.round(ms / 1000) })
  : t("trace.min", { m: Math.floor(ms / 60000), s: Math.floor(ms % 60000 / 1000) });

/** Thinking often titles its parts with **stars**: show those as titles, everything else as it is. */
const thought = text => text.trim().split(/\n{2,}/).map(part => el("p", {}, ...part.split(/\*\*([^*\n]+)\*\*/).map((s, i) => i % 2 ? el("strong", {}, s) : s)));

const step = (s, link) => [el("span", { className: "dot", ariaHidden: "true" }),
  el("div", {}, el("span", {}, s.text), s.outcome ? el("small", {}, s.outcome) : "", s.status === "failed" ? el("span", { className: "sr" }, t("trace.failed")) : "", s.status === "running" ? "" : link(s.tool)),
  el("small", { className: "num" }, s.status === "running" ? took(Date.now() - s.since) : s.ms >= 1000 ? took(s.ms) : "")];

/** A list whose rows are only redrawn when they changed, so a selection or focus is not lost. */
function rows(list, trace, link) {
  trace.forEach((s, i) => {
    const key = s.kind === "thinking" ? s.text.length : `${s.status} ${s.outcome} ${s.status === "running" ? Math.round((Date.now() - s.since) / 1000) : ""}`;
    let li = list.children[i];
    if (!li) list.append(li = el("li", { className: s.kind }));
    if (li.dataset.key === String(key)) return;
    li.dataset.key = key;
    if (s.kind === "tool") li.dataset.status = s.status;
    li.replaceChildren(...(s.kind === "thinking" ? thought(s.text) : step(s, link)).filter(Boolean));
  });
}

/** While the agent works: open, unless the person folded it. */
export function liveTrace(link) {
  const list = el("ol", {}), name = el("summary", {});
  const box = el("details", { className: "trace", open: true }, name, list);
  return { box, update(trace) {
    box.hidden = !trace.length;
    const said = t(trace.at(-1)?.kind === "thinking" ? "trace.thinking" : "trace.working");
    if (name.textContent !== said) name.textContent = said;
    rows(list, trace, link);
  } };
}

const kept = new WeakMap();  // one element per saved trace, so it stays open across repaints
export function savedTrace(trace, ms, link) {
  if (!trace?.length) return "";
  if (kept.has(trace)) return kept.get(trace);
  const steps = trace.filter(s => s.kind === "tool").length, thinking = steps < trace.length;
  const time = ms == null ? "" : took(ms);
  const title = [time ? t(thinking ? "trace.thoughtFor" : "trace.workedFor", { time }) : t("trace.did"), steps ? plural("trace.steps", steps) : ""].filter(Boolean).join(", ");
  const list = el("ol", {}), box = el("details", { className: "trace" }, el("summary", {}, title), list);
  // Drawn when opened: a long chat holds many of these.
  box.addEventListener("toggle", () => { if (box.open) rows(list, trace, link); });
  kept.set(trace, box);
  return box;
}
