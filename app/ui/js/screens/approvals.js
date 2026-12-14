// 7. Approvals: calls Swytchcode held for a human, and the optional cleanup of A (off by default).
import { el, button, chip, call, quiet, busy, head, notice, table, dialog, n, plural } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";

let tab = "ownership", pickedGroup = null, lastReport = null;

export default {
  hint: "No keyboard shortcut can approve. Changed calls need a new review.",
  async render(main, opts = {}) {
    if (opts.tab) tab = opts.tab;
    const rerender = () => go("approvals", { focus: false });
    const [v, info, rv, ci] = await Promise.all([
      quiet("job_view", { filter: "waiting", query: "", offset: 0, limit: 500 }).catch(() => null),
      quiet("settings_info").catch(() => ({ telegram: false })),
      quiet("ownership_review").catch(() => null),
      quiet("cleanup_info").catch(() => null),
    ]);
    // Rows waiting only on B's review are shown in B's review, not as held calls.
    const reviewIds = new Set((rv?.rows ?? []).map(r => r.item));
    const held = (v?.rows ?? []).filter(r => !reviewIds.has(r.id));
    S.approvalsWaiting = v?.matched ?? 0;
    main.append(head("Approvals", held.length || rv ? chip("pending", "Requires approval") : chip("ok", "Nothing waiting"), null, button("Audit log", () => go("log"))));
    main.append(el("div", { className: "tabset", role: "group", ariaLabel: "Phase" },
      ...[["ownership", `Ownership / ${n(v?.matched ?? 0)}`], ["cleanup", `Cleanup / ${n(ci?.enabled ? ci.groups.reduce((t, g) => t + g.files.length, 0) : 0)}`]].map(([id, label]) => {
        const b = el("button", { type: "button", ariaPressed: String(tab === id) }, label);
        b.onclick = () => { tab = id; rerender(); };
        return b;
      })));

    if (tab === "cleanup") { main.append(...cleanupTab(ci, rerender)); return; }
    if (rv) main.append(reviewAsB(rv, rerender));
    if (!held.length) { if (!rv) main.append(notice("No requests need your decision.", "")); return; }

    const channel = info.telegram ? "Telegram (your own bot)" : "Swytchcode approval channel";
    const viewAll = button(held.length === 1 ? "View the call" : `View all ${n(held.length)} calls`, () => dialog({
      title: `Exact calls · ${plural(held.length, "item")}`, wide: true,
      body: [el("p", { className: "quiet small" }, `Job SD-${v.id.slice(0, 6).toUpperCase()} · acting account B · ${v.dest}`),
        table(["Item ID", "Item", "Action", "Held because"], held.map(r => [el("code", {}, r.id), { name: r.path }, r.action === "transfer" ? "drive.permissions (ownership)" : "drive.files.copy", { note: r.note ?? "" }]))],
      actions: [button("Back to review", ev => ev.currentTarget.closest("dialog").close())],
    }));
    const retry = button("Retry held calls", async ev => busy(ev.currentTarget, async () => {
      await call("start_move", { plan: v.id });
      S.running = true;
      go("move");
    }), { primary: true, disabled: S.running });
    main.append(el("div", { className: "approval" },
      el("div", { className: "queue" }, el("span", { className: "label" }, "Review group"),
        el("button", { type: "button", className: "queueRow", ariaPressed: "true" }, el("span", { className: "label" }, `HELD-${v.id.slice(0, 4).toUpperCase()}`), el("strong", {}, plural(held.length, "held call")), el("span", { className: "small quiet" }, "Account B"))),
      el("div", { className: "detail" },
        chip("pending", "Requires approval"),
        el("h2", {}, `${plural(held.length, "call")} held by a Swytchcode rule`),
        el("p", {}, "These calls did not run. Approve them where your approval channel asks, then retry. Calls already done are not sent again."),
        el("dl", {}, ...[["Acting account", v.dest], ["From", v.source], ["Channel", channel], ["Scope", `${plural(held.length, "item")}, one decision each`]].map(([k, x]) => el("div", {}, el("dt", {}, k), el("dd", { className: "mono" }, x)))),
        notice("Grouped review unavailable. Use the configured approval channel.", "warn"),
        el("div", { className: "actions" }, viewAll, retry))));
  },
};

// B's side of an ownership transfer: B reviews the exact list, then accepts it in one decision.
// If the list changes (a new offer, a withdrawn one), the review id changes and accept is refused.
function reviewAsB(rv, rerender) {
  const out = el("p", { role: "status" });
  const accept = button(`Accept ${plural(rv.rows.length, "request")} as B`, () => {
    const yes = button("Accept as B", async ev => busy(ev.currentTarget, async () => {
      try {
        const k = await call("accept_ownership", { review: rv.id });
        d.close();
        out.textContent = `Accepted ${plural(k, "request")}. Start the move again to finish them.`;
        setTimeout(rerender, 1200);
      } catch (e) { d.close(); out.textContent = String(e); }
    }), { primary: true });
    const no = button("Cancel", () => d.close());
    const d = dialog({
      title: `Accept OW-${rv.id}?`,
      body: [el("p", {}, `B (${rv.actor}) becomes the owner of ${plural(rv.rows.length, "file")}. A (${rv.source}) keeps editor access. Nothing is deleted from A.`)],
      actions: [no, yes],
    });
  }, { primary: true });
  return el("div", { className: "approval" },
    el("div", { className: "queue" }, el("span", { className: "label" }, "Review group"),
      el("button", { type: "button", className: "queueRow", ariaPressed: "true" }, el("span", { className: "label" }, `OW-${rv.id}`), el("strong", {}, plural(rv.rows.length, "ownership request")), el("span", { className: "small quiet" }, "Account B"))),
    el("div", { className: "detail" },
      chip("pending", "Requires approval"),
      el("h2", {}, `B must accept ${plural(rv.rows.length, "ownership request")}`),
      el("dl", {}, ...[["Acting account", `B · ${rv.actor}`], ["From", `A · ${rv.source}`], ["Method", "drive.permissions.update"], ["Change", "role=owner · transferOwnership=true"], ["Effect", "B becomes owner. A keeps editor access."]].map(([k, x]) => el("div", {}, el("dt", {}, k), el("dd", { className: "mono" }, x)))),
      table(["#", "Item ID", "Item"], rv.rows.map((r, i) => [`OW-${rv.id}-${String(i + 1).padStart(3, "0")}`, el("code", {}, r.item), { name: r.path }]), "Exact requests"),
      el("div", { className: "actions" }, button("Defer", () => { out.textContent = "Deferred. Ownership stays in A until B accepts."; }), accept),
      out));
}

// Cleanup of A: off until turned on, then one reviewed group of up to 100 originals at a time.
// Only verified copies with a matching checksum are offered; each file is rechecked before its call.
function cleanupTab(ci, rerender) {
  const out = [];
  if (!ci) return [notice("Verify copies before reviewing cleanup.", "", button("Open verification", () => go("verify")))];
  if (lastReport) {
    const r = lastReport;
    out.push(notice(`${plural(r.trashed, "original")} moved to Trash in A. Drive keeps them in Trash for 30 days.${r.kept_back.length ? ` ${plural(r.kept_back.length, "original")} stayed in A.` : ""}${r.stopped ? ` Stopped: ${r.stopped}. Trash the group again to finish it.` : ""}`, r.stopped ? "warn" : ""));
    if (r.kept_back.length) out.push(table(["Item", "Why it stayed"], r.kept_back.map(([path, why]) => [{ name: path }, { note: why }]), "Originals kept in A"));
    lastReport = null;
  }
  if (!ci.enabled) {
    const on = button("Turn on cleanup", () => {
      const d = dialog({
        title: "Turn on cleanup of A?",
        body: [el("p", {}, "Cleanup moves originals in A to Trash after their copies in B pass checksum verification. Nothing is deleted, and nothing moves until you approve a group."),
          el("p", { className: "quiet" }, "Transfers, Google Docs, shared files, failures and anything without a matching checksum always stay in A.")],
        actions: [button("Keep originals", () => d.close()), button("Turn on", async ev => busy(ev.currentTarget, async () => { await call("cleanup_enable", { on: true }); d.close(); rerender(); }), { primary: true })],
      });
    });
    out.push(notice(`Cleanup is off. Every original stays in A.${ci.trashed ? ` ${plural(ci.trashed, "original")} already in Trash.` : ""}`, "", on));
    return out;
  }
  const off = button("Turn off cleanup", async ev => busy(ev.currentTarget, async () => { await call("cleanup_enable", { on: false }); rerender(); }), { flat: true });
  if (!ci.groups.length) {
    out.push(notice(`No originals qualify for cleanup. ${plural(ci.trashed, "original")} in Trash, ${n(ci.kept)} kept.`, "", off));
    return out;
  }
  const g = ci.groups.find(x => x.review === pickedGroup) ?? ci.groups[0];
  pickedGroup = g.review;
  const queue = el("div", { className: "queue" }, el("span", { className: "label" }, "Review groups"),
    ...ci.groups.map(x => {
      const b = el("button", { type: "button", className: "queueRow", ariaPressed: String(x.review === g.review) }, el("span", { className: "label" }, x.id), el("strong", {}, plural(x.files.length, "original")), el("span", { className: "small quiet" }, x.folder));
      b.onclick = () => { pickedGroup = x.review; rerender(); };
      return b;
    }));
  const status = el("p", { role: "status" });
  const viewAll = button(`View all ${n(g.files.length)} files`, () => dialog({
    title: `${g.id} · exact files`, wide: true,
    body: [el("p", { className: "quiet small" }, `Acting account A · ${ci.source} · review ${g.review}`),
      table(["Source ID", "Item", "MD5", "Copy in B"], g.files.map(f => [el("code", {}, f.source), { name: f.path }, el("code", {}, f.md5), el("code", {}, f.dest)]))],
    actions: [button("Back to review", ev => ev.currentTarget.closest("dialog").close())],
  }));
  const keep = button("Keep originals", async ev => busy(ev.currentTarget, async () => {
    try { const k = await call("cleanup_keep", { review: g.review }); status.textContent = `Kept ${plural(k, "original")} in A.`; pickedGroup = null; setTimeout(rerender, 800); }
    catch (e) { status.textContent = String(e); }
  }));
  const trash = button(`Trash ${n(g.files.length)} in A`, () => {
    const d = dialog({
      title: `Move ${plural(g.files.length, "original")} to Trash?`,
      body: [el("p", {}, `These ${n(g.files.length)} copies passed checksum verification in B. Only the matching originals in A (${ci.source}) move to Trash.`),
        el("p", { className: "quiet" }, "Each file is checked again on both sides right before its call. A file that changed stays in A. Trash keeps files for 30 days; nothing is deleted.")],
      actions: [button("Keep originals", () => d.close()), button(`Trash ${n(g.files.length)} in A`, async ev => busy(ev.currentTarget, async () => {
        status.textContent = "Moving originals to Trash, one checked call at a time…";
        try { lastReport = await call("cleanup_trash", { review: g.review }); d.close(); pickedGroup = null; rerender(); }
        catch (e) { d.close(); status.textContent = String(e); }
      }), { primary: true })],
    });
  }, { primary: true, disabled: S.running });
  const i = ci.groups.indexOf(g) + 1;
  out.push(el("div", { className: "approval" }, queue,
    el("div", { className: "detail" },
      chip("pending", "Requires approval"),
      el("h2", {}, `Move ${plural(g.files.length, "original")} to Trash?`),
      el("p", {}, `These ${n(g.files.length)} copies passed checksum verification in B. Only the matching originals in A move to Trash.`),
      el("dl", {}, ...[["Acting account", `A · ${ci.source}`], ["Copies in", `B · ${ci.dest}`], ["Folder", g.folder], ["Group", `${g.id} · group ${i} of ${ci.groups.length}`], ["Review", g.review], ["Tool", "drive.files.update with trashed=true"], ["Evidence", "MD5 match, B owns the copy"]].map(([k, x]) => el("div", {}, el("dt", {}, k), el("dd", { className: "mono" }, x)))),
      el("div", { className: "actions" }, viewAll, keep, trash), status, off)));
  return out;
}
