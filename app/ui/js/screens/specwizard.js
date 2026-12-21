// The migration spec on the Console (B6a). Manual draws a 5-step wizard that writes the spec;
// Agentic shows it in a status panel above the chat. Both read and write the one saved spec
// (F-110), so the two views can never describe different moves.
import { el, button, busy, chip, notice, quiet, call, n, plural, listen, say } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { typeName } from "../providers.js";
import { eta } from "../eta.js";
import { t } from "../strings.js";

const STEPS = ["Source", "Destination", "Scope", "Rules", "Review"];
const NAME = 80, PREFIXES = 200;
let seq = 0;
const uid = () => `spec-${++seq}`;

// The wizard's draft survives switching screens in this window; Review saves it.
let draft = null, step = 0;

const isDrive = p => p?.kind === "google_drive";
const samePlace = (a, b) => !!a && !!b && a.kind === b.kind && (isDrive(a) ? a.account?.toLowerCase() === b.account?.toLowerCase() : a.name === b.name);
const placeLabel = (p, endpoints) => isDrive(p) ? `Google Drive · ${p.account}`
  : (e => e ? `${typeName(e.kind)} · ${e.name}${e.bucket ? ` (${e.bucket})` : ""}` : `Storage · ${p.name}`)(endpoints.find(e => e.name === p.name));

function fresh() {
  return { version: 1, name: "", source: null, destination: null, scope: { include: [], exclude: [] }, method: "copy", conflicts: "keep_both", verify: "checksum", schedule: { kind: "once" } };
}

function row(label, control, hint) {
  const id = uid();
  control.setAttribute("aria-labelledby", id);
  return el("div", { className: "askfield" }, el("span", { className: "label", id }, label), control, hint ? el("small", { className: "quiet" }, hint) : null);
}

/** Radio pills. options: [value, label, disabledReason?]. */
function pills(options, current, onPick) {
  const name = uid(), box = el("div", { className: "pills", role: "radiogroup" });
  for (const [value, label, off] of options) {
    const input = el("input", { type: "radio", name, value, checked: value === current, disabled: !!off });
    input.onchange = () => onPick(value);
    box.append(el("label", { title: off || "" }, input, el("span", {}, label)));
  }
  return box;
}

/** Places for one side: the connected Google account for that side, then saved storage. */
function places(side, endpoints) {
  const acct = side === "source" ? S.accounts.source : S.accounts.dest;
  const list = [];
  if (acct?.email) list.push({ kind: "google_drive", account: acct.email });
  for (const e of endpoints) list.push({ kind: "endpoint", name: e.name });
  return list;
}

function placeStep(side, endpoints, redraw) {
  const key = side === "source" ? "source" : "destination";
  const list = places(side, endpoints);
  const other = side === "source" ? draft.destination : draft.source;
  if (!list.length) return [notice(side === "source" ? "Connect Account A or add a storage account first." : "Connect Account B or add a storage account first.", "", button("Open Connect", () => go("accounts")))];
  const name = uid();
  const group = el("div", { className: "specplaces", role: "radiogroup", ariaLabel: side === "source" ? "Where the files are now" : "Where they go" });
  for (const p of list) {
    const clash = samePlace(p, other);
    const input = el("input", { type: "radio", name, checked: samePlace(p, draft[key]), disabled: clash });
    input.onchange = () => { draft[key] = p; if (key === "source") draft.scope = { include: [], exclude: [] }; redraw(); };
    group.append(el("label", { className: "specplace" }, input, el("span", {}, placeLabel(p, endpoints)), clash ? el("small", { className: "quiet" }, side === "source" ? "already the destination" : "already the source") : null));
  }
  return [group, el("p", { className: "quiet small" }, "Google accounts come from Connect. Storage accounts are the ones saved there or by the agent.")];
}

function scopeStep(redraw) {
  const out = [];
  if (isDrive(draft.source)) {
    const top = S.scan?.top ?? [];
    if (!top.length) return [notice("Scan Account A to choose folders. Without a scan the spec can only cover everything.", "", button("Open Scan", () => go("inventory", { rescan: !S.scan })))];
    out.push(el("p", { className: "quiet small" }, "Pick what moves. Nothing picked means everything; Leave out skips a folder and everything in it."));
    const rows = top.slice(0, PREFIXES).map(node => {
      const cur = draft.scope.include.includes(node.id) ? "include" : draft.scope.exclude.includes(node.id) ? "exclude" : "";
      const sel = el("select", { ariaLabel: `Scope for ${node.name}` },
        ...[["", "As the rest"], ["include", "Move"], ["exclude", "Leave out"]].map(([v, l]) => el("option", { value: v, selected: v === cur }, l)));
      sel.onchange = () => {
        draft.scope.include = draft.scope.include.filter(x => x !== node.id);
        draft.scope.exclude = draft.scope.exclude.filter(x => x !== node.id);
        if (sel.value) draft.scope[sel.value].push(node.id);
      };
      // Names come from Drive: plain text only.
      return el("div", { className: "specscope" }, el("span", { className: "name" }, node.name), el("span", { className: "quiet small mono" }, node.folder ? `${plural(node.files, "file")} · ${node.size}` : node.size), sel);
    });
    out.push(el("div", { className: "specscopes" }, ...rows));
  } else {
    const box = (key, label, hint) => {
      const t = el("textarea", { rows: 3, spellcheck: false, placeholder: "photos/2024/" });
      t.value = draft.scope[key].join("\n");
      t.oninput = () => { draft.scope[key] = t.value.split("\n").map(s => s.trim()).filter(Boolean).slice(0, PREFIXES); };
      return row(label, t, hint);
    };
    out.push(box("include", "Prefixes to move", "One per line. Empty means the whole bucket. A storage plan copies one prefix; save a spec per prefix for more."), box("exclude", "Prefixes to leave out", "One per line."));
  }
  const cap = el("input", { type: "number", min: 1, step: 1, inputMode: "numeric", value: draft.scope.max_items ?? "" });
  cap.oninput = () => { const v = Number(cap.value); if (cap.value && Number.isInteger(v) && v > 0) draft.scope.max_items = v; else delete draft.scope.max_items; };
  out.push(row("Item limit (optional)", cap, "The plan is refused if the scope holds more items than this."));
  return out;
}

function rulesStep(redraw) {
  const drive = isDrive(draft.source) && isDrive(draft.destination);
  if (!drive && draft.method === "transfer") draft.method = "copy";
  if (!drive) delete draft.methods;
  if (isDrive(draft.destination) && draft.verify === "read_back") draft.verify = "checksum";
  const sched = draft.schedule.kind;
  const hours = el("input", { type: "number", min: 1, max: 168, step: 1, value: draft.schedule.every_hours ?? 24 });
  hours.oninput = () => { const v = Number(hours.value); if (Number.isInteger(v)) draft.schedule.every_hours = v; };
  return [
    row("Method", pills([["copy", "Copy"], ["transfer", "Transfer ownership", drive ? "" : "Only between two Google accounts"]], draft.method, v => { draft.method = v; redraw(); }),
      draft.method === "transfer" ? "B becomes the owner and A keeps editor access. Nothing is deleted from A." : "B gets its own copies. A keeps every original."),
    drive ? folderMethods() : null,
    row("If the destination already has it", pills([["keep_both", "Keep both"], ["skip", "Skip"]], draft.conflicts, v => { draft.conflicts = v; redraw(); }), "Skip leaves out files an earlier move already copied. Nothing is ever overwritten."),
    row("Verify", pills([["size", "Size"], ["checksum", "Checksum"], ["read_back", "Read back", isDrive(draft.destination) ? "Not for Google Drive" : ""]], draft.verify, v => { draft.verify = v; redraw(); }),
      "Checksum compares the provider's hash; read back downloads each copy again."),
    row("When", pills([["once", "Once"], ["delta", "Once, then keep in sync"]], sched, v => { draft.schedule = v === "once" ? { kind: "once" } : { kind: "delta", every_hours: 24 }; redraw(); })),
    sched === "delta" ? row("Every (hours)", hours, "1 to 168. Later runs copy only new and changed items.") : null,
  ].filter(Boolean);
}

/** Drive to Drive: a top folder can have its own method; everything inside follows it. */
function folderMethods() {
  const folders = (S.scan?.top ?? []).filter(x => x.folder).slice(0, PREFIXES);
  if (!folders.length) return null;
  const rows = folders.map(node => {
    const cur = draft.methods?.[node.id] ?? "";
    const sel = el("select", { ariaLabel: `Method for ${node.name}` },
      ...[["", "As above"], ["copy", "Copy"], ["transfer", "Transfer ownership"]].map(([v, l]) => el("option", { value: v, selected: v === cur }, l)));
    sel.onchange = () => {
      const m = { ...(draft.methods ?? {}) };
      if (sel.value) m[node.id] = sel.value; else delete m[node.id];
      if (Object.keys(m).length) draft.methods = m; else delete draft.methods;
    };
    return el("div", { className: "specscope" }, el("span", { className: "name" }, node.name), el("span", { className: "quiet small mono" }, plural(node.files, "file")), sel);
  });
  return el("details", { className: "specmethods", open: !!draft.methods },
    el("summary", {}, "A different method for some folders"),
    el("p", { className: "quiet small" }, "Everything inside a folder follows it."),
    el("div", { className: "specscopes" }, ...rows));
}

function reviewStep(main, redraw) {
  const name = el("input", { type: "text", maxLength: NAME, autocomplete: "off", value: draft.name, placeholder: "e.g. Photos to the new account" });
  name.oninput = () => { draft.name = name.value; };
  const result = el("div", { role: "status" });
  const check = async (save, btn) => {
    result.replaceChildren();
    try {
      const v = await busy(btn, () => call("spec_save", { spec: draft, save }));
      result.append(summaryBox(v, save));
    } catch (e) { result.append(notice(String(e), "error")); }
  };
  return [row("Name", name, "Shown on the plan, the Approve card and the report."),
    el("div", { className: "actions" },
      button("Check", ev => check(false, ev.currentTarget)),
      button("Save spec", ev => check(true, ev.currentTarget), { primary: true })),
    result];
}

/** The saved or checked spec: its one-line summary, hash and the next step. */
function summaryBox(v, saved) {
  const drive = isDrive(v.spec.source) && isDrive(v.spec.destination);
  const stores = !isDrive(v.spec.source) && !isDrive(v.spec.destination);
  const out = el("div", { role: "status" });
  const next = saved && drive
    ? button(v.planned ? "Open the plan" : "Build plan", ev => buildPlan(v, ev.currentTarget), { primary: true })
    : saved && stores ? button(t("specPlan.build"), ev => buildObjectsPlan(v, ev.currentTarget, out), { primary: true }) : null;
  return el("div", { className: "notice specsummary" },
    el("p", {}, v.summary),
    el("p", { className: "quiet small mono" }, `spec ${v.hash.slice(0, 12)}${saved ? " · saved" : " · checked, not saved"}`),
    next, out);
}

const size = b => b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : b >= 1e3 ? `${Math.round(b / 1e3)} KB` : plural(b, "byte");

/** Endpoint to endpoint: list both sides into a plan file and show what a person approves. */
async function buildObjectsPlan(v, btn, out) {
  try {
    const p = await busy(btn, () => call("objects_plan_from_spec", { hash: v.hash }));
    btn.textContent = t("specPlan.again");
    const cmd = el("code", { className: "mono" }, p.command);
    const copy = button(t("specPlan.copyCmd"), async () => {
      try { await navigator.clipboard.writeText(p.command); say(t("specPlan.copied")); } catch { /* the command stays selectable */ }
    });
    out.replaceChildren(el("div", { className: "objplan" },
      el("p", {}, t("specPlan.counts", { items: plural(p.items, "object"), size: size(p.bytes), skipped: n(p.skipped) })),
      el("p", { className: "quiet small" }, p.route === "streamed"
        ? t("specPlan.streamed", { read: size(p.source_reads), write: size(p.dest_writes), verify: size(p.verify_reads) })
        : t("specPlan.serverSide")),
      ...p.skips.slice(0, 5).map(([key, why]) => el("p", { className: "quiet small" }, t("specPlan.skip", { key, why }))),
      ...p.notes.map(x => el("p", { className: "quiet small" }, x)),
      el("p", { className: "quiet small mono" }, t("specPlan.hash", { hash: p.hash.slice(0, 12) })),
      el("p", { className: "small" }, t("specPlan.start")),
      el("pre", { className: "cmd" }, cmd), copy));
  } catch { /* call() already said why */ }
}

async function buildPlan(v, btn) {
  try {
    const plan = await busy(btn, () => call("plan_from_spec", { hash: v.hash }));
    S.plan = { ...plan, specHash: v.hash };
    S.job = { ...(S.job ?? {}), id: plan.job };
    go("plan", { spec: v });
  } catch { /* call() already said why */ }
}

/** Manual's Console: the wizard. */
export async function wizard(main) {
  const [current, endpoints] = await Promise.all([quiet("spec_current").catch(() => null), quiet("list_endpoints").catch(() => [])]);
  if (!main.isConnected) return;
  if (!draft) {
    draft = current ? structuredClone(current.spec) : fresh();
    if (!draft.scope.exclude) draft.scope.exclude = [];
    step = current ? 4 : 0;
  }
  const body = el("div", { className: "specbody" });
  const stepper = el("ol", { className: "specsteps", ariaLabel: "Spec steps" });
  const back = button("Back", () => { step--; redraw(); });
  const next = button("Next", () => { if (ready(step)) { step++; redraw(); } }, { primary: true });
  const why = el("p", { className: "quiet small", role: "status" });
  const ready = i => {
    const miss = [!draft.source && "Pick where the files are now.", !draft.destination && "Pick where they go."][i];
    why.textContent = miss || "";
    return !miss;
  };
  function redraw() {
    stepper.replaceChildren(...STEPS.map((label, i) => {
      const b = el("button", { type: "button", className: "flat", ariaCurrent: i === step ? "step" : null, disabled: i > step && !(i <= 2 ? draft.source && (i < 2 || draft.destination) : draft.source && draft.destination) }, `${i + 1}. ${label}`);
      b.onclick = () => { step = i; redraw(); };
      return el("li", {}, b);
    }));
    const parts = [placeStep.bind(null, "source", endpoints, redraw), placeStep.bind(null, "dest", endpoints, redraw), () => scopeStep(redraw), () => rulesStep(redraw), () => reviewStep(main, redraw)][step]();
    body.replaceChildren(el("h2", {}, STEPS[step]), ...parts);
    back.hidden = step === 0;
    next.hidden = step === STEPS.length - 1;
    why.textContent = "";
  }
  const reset = button("Start over", () => { draft = fresh(); step = 0; redraw(); }, { flat: true });
  main.append(el("section", { className: "box specwizard", ariaLabel: "Migration spec" },
    el("div", { className: "boxhead" }, stepper, reset),
    body,
    el("div", { className: "boxfoot" }, why, el("div", { className: "actions" }, back, next))));
  if (current) main.append(el("p", { className: "quiet small" }, `Saved spec: ${current.summary}`));
  redraw();
}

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
    const p = S.progress ?? S.job?.progress;
    const jobId = S.job?.id ? `SD-${S.job.id.slice(0, 6).toUpperCase()}` : null;
    const left = eta();
    const move = S.running && p?.total ? `${n(p.done)} of ${n(p.total)} moved${p.failed ? ` · ${n(p.failed)} failed` : ""}${left ? ` · ${left}` : ""}`
      : p?.total ? `${n(p.done)} of ${n(p.total)} done` : "No move yet";
    // replaceChildren turns null into the text "null", so drop empty slots first (F-140).
    box.replaceChildren(...[
      el("div", {}, el("span", { className: "label" }, "Spec"),
        v ? el("span", {}, v.spec.name) : el("span", { className: "quiet" }, "None yet. Tell the agent what to move, or switch to Manual."),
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
