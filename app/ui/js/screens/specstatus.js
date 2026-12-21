// The saved spec, the plan built from it and the running move, in one line above the chat (F-110).
import { el, button, chip, quiet, n, listen } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { eta } from "../eta.js";

// One panel at a time is on screen. It reads the spec again when the agent or the CLI saves
// one (the app's file watcher) and repaints the move line on progress. No polling.
let panel = null;
let frame = 0;
const repaint = refetch => () => {
  if (!panel?.isConnected) return;
  if (refetch) return panel.paint(true);
  if (!frame) frame = requestAnimationFrame(() => { frame = 0; panel?.isConnected && panel.paint(false); });
};
listen("agent-files", repaint(true));
for (const name of ["progress", "finished", "failed"]) listen(name, repaint(false));

/** A delta spec's next run: when it is due, and the way to start it (scan, then build). */
function nextRun(at) {
  const due = at * 1000 <= Date.now();
  const when = new Date(at * 1000).toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
  return el("div", {}, el("span", { className: "label" }, "Changes"),
    el("span", {}, due ? "Due now: scan A, then build the plan again. Only new and changed files go." : `Next check due ${when}`),
    due ? button("Scan for changes", () => go("inventory", { rescan: "fresh" }), { flat: true }) : null);
}

/** Agentic's status panel: the saved spec, the plan built from it, and the running move. */
export function statusPanel() {
  const box = el("section", { className: "specstatus", ariaLabel: "Migration status" });
  let v = null;
  box.paint = async refetch => {
    if (refetch) v = await quiet("spec_current").catch(() => null);
    if (!box.isConnected) return;
    box.hidden = !v;  // nothing to say without a spec
    const p = S.progress ?? S.job?.progress;
    const jobId = S.job?.id ? `SD-${S.job.id.slice(0, 6).toUpperCase()}` : null;
    const left = eta();
    const move = S.running && p?.total ? `${n(p.done)} of ${n(p.total)} moved${p.failed ? ` · ${n(p.failed)} failed` : ""}${left ? ` · ${left}` : ""}`
      : p?.total ? `${n(p.done)} of ${n(p.total)} done` : "No move yet";
    // replaceChildren turns null into the text "null", so drop empty slots first (F-140).
    box.replaceChildren(...[
      el("div", {}, el("span", { className: "label" }, "Spec"),
        v ? el("span", {}, v.spec.name) : null,
        v ? el("span", { className: "quiet small mono", title: v.summary }, ` · ${v.hash.slice(0, 12)}`) : null),
      el("div", {}, el("span", { className: "label" }, "Plan"),
        jobId ? el("span", { className: "mono" }, jobId) : el("span", { className: "quiet" }, "Not built"),
        v?.planned ? chip("ok", "From this spec") : null),
      el("div", {}, el("span", { className: "label" }, "Move"), el("span", {}, move)),
      v?.next_run ? nextRun(v.next_run) : null].filter(Boolean));
  };
  panel = box;
  box.paint(true);
  return box;
}
