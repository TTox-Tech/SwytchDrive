// 4. Plan: the dry run. Explains every group and locks the run to the reviewed version.
import { el, button, chip, call, busy, head, metrics, notice, table, dialog, n, plural } from "../ui.js";
import { S } from "../state.js";
import { go, refreshChrome } from "../app.js";
import { askToNotify } from "../notify.js";

function review(g) {
  if (g.skipped && g.skipped === g.items) return chip("bad", "Restricted");
  if (g.skipped) return chip("pending", `${n(g.skipped)} stay in A`);
  if (g.transfer) return chip("pending", "B must accept");
  return chip("ok", "Ready");
}

// Copies are capped by Google at 750 GB a day into B; transfers move no bytes. The move's own
// speed is measured once it runs (Move shows it).
function copyTime(p) {
  if (!p.copy_days) return p.transfer ? "Transfers move no data, so Google's 750 GB a day copy limit doesn't apply." : "Nothing here counts toward Google's 750 GB a day copy limit.";
  return p.copy_days === 1 ? `Copies ${p.copy_size}: within Google's 750 GB a day.` : `Copies ${p.copy_size}: at least ${p.copy_days} days at Google's 750 GB a day.`;
}

export default {
  hint: "A dry run. Nothing changes in either account until you start the move.",
  async render(main, opts = {}) {
    // A plan built from the saved spec (Manual's Review step) is shown as built: the spec sets
    // scope and method, so this screen doesn't rebuild it from Scan's ticks.
    const spec = opts.spec && S.plan?.specHash === opts.spec.hash ? opts.spec : null;
    const rerender = () => go("plan", { focus: false, spec });
    if (!spec && !S.picked.size) {
      main.append(head("Plan", chip("info", "Dry run")), notice("Select at least one eligible item in Scan.", "", button("Open Scan", () => go("inventory"))));
      return;
    }
    if (S.running) {
      main.append(head("Plan", chip("info", "Locked")), notice("This run is locked. Let it finish or pause it before planning again.", "", button("Open move", () => go("move"))));
      return;
    }
    const status = el("p", { role: "status", className: "quiet" }, "Checking methods and available space. No changes are being made.");
    main.append(status);
    if (!spec) try {
      const candidate = await call("plan", { select: [...S.picked], copy: S.mode === "copy", per: S.per });
      if (!main.isConnected) return;
      S.plan = candidate;
    } catch (e) {
      status.replaceWith(notice(String(e), "error", button("Refresh plan", rerender)));
      return;
    }
    status.remove();
    const p = S.plan, a = S.accounts.source, b = S.accounts.dest;
    const start = button("Start move", () => confirmStart(p), { primary: true, disabled: !p.fits });
    main.append(head("Plan", chip("info", spec ? "From spec" : "Dry run"), [el("b", {}, "A"), a?.email ?? "", "→", el("b", {}, "B"), b?.email ?? ""],
      spec ? button("Edit spec", () => go("console")) : button("Review scope", () => go("inventory")), start));

    main.append(metrics([["In scope", n(p.in_scope)], ["Planned size", p.needed], ["Free in B", p.free ?? "No limit"], ["Excluded", n(p.excluded)]]));

    const method = el("div", { className: "filtergroup", role: "group", ariaLabel: "Method" },
      ...[["transfer", "Transfer ownership"], ["copy", "Copy"]].map(([v, label]) => {
        const btn = el("button", { type: "button", ariaPressed: String(S.mode === v) }, label);
        btn.onclick = () => { S.mode = v; rerender(); };
        return btn;
      }));
    const specLine = spec && el("span", { className: "quiet small" }, `${spec.spec.name} · spec ${spec.hash.slice(0, 12)}`);
    main.append(el("div", { className: "box" },
      el("div", { className: "boxhead" }, el("h2", {}, "Transfer methods"), spec ? specLine : method),
      table(["Source", "Method", "#Items", "#Size", "Review"], p.groups.map(g => [{ name: g.name }, spec ? g.method : methodPick(g, rerender), { num: n(g.items) }, { num: g.size }, review(g)]), "Plan by top folder"),
      el("div", { className: "boxfoot" }, el("span", { className: "quiet" }, copyTime(p)), el("span", { className: "mono" }, `Keeps ${p.margin} spare in B`))));

    const notes = [];
    if (!spec && Object.keys(S.per).length) notes.push(notice("The default method applies only where Scan has no override. Check the effective file counts below before confirming."));
    notes.push(metrics([["Copies", n(p.copy)], ["Transfers", n(p.transfer)], ["Folders", n(p.folders)], ["Held or skipped", n(p.excluded)]]));
    if (!p.fits) notes.push(notice(`B doesn't have room for this plan (needs ${p.needed} plus ${p.margin} spare, has ${p.free}). Free space in B or pick less.`, "error", button("Review scope", () => go("inventory"))));
    if (p.transfer) notes.push(notice(`${plural(p.transfer, "ownership request")} need B. B becomes the owner, A keeps editor access. Nothing is deleted from A.`, "", button("Review policies", () => go("settings", { tab: "policies" }), { flat: true })));
    if (!p.transfer) notes.push(notice("B gets its own copies. A keeps every original.", ""));
    if (p.copy_days > 1) notes.push(notice(`Google lets B take in 750 GB of copies a day, so the ${p.copy_size} of copies need at least ${p.copy_days} days. The move pauses at the limit, says when to resume, and loses nothing. Transfers don't count toward it.`, "warn"));
    if (p.unchanged) notes.push(notice(`Delta run: ${plural(p.unchanged, "item")} unchanged since the last run are left out. New and changed files go into the same folders in B; an earlier copy of a changed file stays.`, ""));
    if (p.skipped.length) notes.push(el("details", { className: "notice" }, el("summary", {}, `${plural(p.excluded, "item")} stay in A`), el("ul", {}, ...p.skipped.map(s => el("li", { className: "small" }, s)))));
    main.append(...notes);
    S.job = { ...(S.job ?? {}), id: p.job };
    refreshChrome();
  },
};

// A method per top folder. "Leave in A" groups (all skipped) have nothing to choose.
function methodPick(g, rerender) {
  if (!g.id || g.items === g.skipped || (g.transfer && g.copy)) return g.method;
  const cur = S.per[g.id] ?? S.mode;
  const sel = el("select", { ariaLabel: `Method for ${g.name}` },
    ...[["copy", "Copy"], ["transfer", "Transfer ownership"]].map(([v, label]) => el("option", { value: v, selected: v === cur }, label)));
  sel.onchange = () => { S.per[g.id] = sel.value; rerender(); };
  return sel;
}

function confirmStart(p) {
  const a = S.accounts.source, b = S.accounts.dest;
  const go_ = button("Start move", async ev => busy(ev.currentTarget, async () => {
    askToNotify();
    d.close();
    go("move", { start: true, plan: p.job });
  }), { primary: true });
  const cancel = button("Cancel", () => d.close());
  const d = dialog({
    title: "Start this move?",
    body: [el("dl", {},
      ...[["From", `A · ${a?.email}`], ["To", `B · ${b?.email}`], ["Plan", p.job ? `SD-${p.job.slice(0, 6).toUpperCase()}` : "unsaved"], ["Items", n(p.in_scope)], ["Size", p.needed], ["Excluded", n(p.excluded)], ["Method", p.transfer && p.copy ? "Transfer and copy" : p.transfer ? "Transfer ownership" : "Copy"]]
        .map(([k, v]) => el("div", {}, el("dt", {}, k), el("dd", { className: "mono" }, v)))),
      el("p", {}, p.transfer ? `${plural(p.transfer, "ownership transfer")} will wait for B. Nothing will be deleted from A.` : "Nothing will be deleted from A.")],
    actions: [cancel, go_],
  });
}
