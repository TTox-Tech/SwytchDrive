// 5. Verify: is everything there, and is it the same? Checksums where Google gives one, the owner by
// ID, never size alone. Cleaning up the originals starts here and is off until it is turned on.
import { el, button, chip, call, quiet, busy, head, notice, table, dialog, n, say } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { jobName, splitPath } from "./move.js";
import { alertBox } from "./plan.js";
import { openDraft, route } from "../movedraft.js";
import { storageRuns, storageVerify } from "./storage.js";
import { problemCell } from "../problem.js";
import { t, plural } from "../strings.js";

function outcome(g) {
  const moving = g.items - g.skipped;
  if (!moving) return chip("quiet", t("verify.stays"));
  if (g.mismatch) return chip("bad", t("verify.nMismatch", { n: n(g.mismatch) }));
  if (g.failed) return chip("bad", t("verify.nFailed", { n: n(g.failed) }));
  if (g.verified === moving) return chip("ok", t("status.verified"));
  if (g.waiting) return chip("pending", t("verify.nWaiting", { n: n(g.waiting) }));
  return chip("pending", t("verify.nLeft", { n: n(moving - g.verified) }));
}

async function saveReport(btn) {
  await busy(btn, async () => {
    let r;
    try { r = await call("signed_report"); } catch { say(t("report.failed"), true); return; }
    // F-108: counts, the plan's fingerprint and the head of the call log, signed with ML-DSA-65 and Ed25519.
    const cmd = `swytchdrive report --verify ${r.path}`;
    const d = dialog({ title: t("report.saved"), body: [el("code", {}, r.path), el("p", {}, t("report.check")), el("pre", { className: "cmd" }, el("code", {}, cmd)),
      el("dl", { className: "compact" }, ...[["report.signedBy", el("code", {}, `${r.signer.slice(0, 16)}…`)], ["report.contains", t("report.counts")]].map(([k, v]) => el("div", {}, el("dt", {}, t(k)), el("dd", {}, v))))],
      actions: [button(t("specPlan.copyCmd"), async () => { try { await navigator.clipboard.writeText(cmd); say(t("specPlan.copied")); } catch { /* selectable above */ } }), button(t("plan.done"), () => d.close(), { primary: true })] });
  });
}

// Copies that verify refused: say so first, name them, and offer one way on.
async function mismatches(v) {
  const p = v.progress, bad = await quiet("job_view", { filter: "mismatch", query: "", offset: 0, limit: 50 }).catch(() => null);
  const again = button(t("verify.copyAgain"), ev => busy(ev.currentTarget, async () => {
    await call("copy_again", { ids: [] });
    S.progress = null;
    go("move", { start: true, plan: v.id });
  }), { primary: true, disabled: S.running });
  return [alertBox("bad", plural("verify.mismatch", p.mismatch, { n: n(p.mismatch) }), t("verify.mismatchText", { to: v.dest }), again),
    bad?.rows.length ? el("div", { className: "sectionhead" }, el("h2", {}, t("verify.wrong"))) : "", bad?.rows.length ? el("div", { className: "plain" }, rowsTable(bad.rows, "verify.wrong")) : ""];
}
const rowsTable = (rows, title) => table([t("scan.name"), t("move.folder"), t("verify.different")], rows.slice(0, 50).map(r => { const [name, folder] = splitPath(r.path); return [{ name }, { note: folder }, { note: r.note ? problemCell(r.note) : t("verify.notChecked") }]; }), t(title));

// Google or a rule said no: who, which copy, and the reason as it was given.
function noAccess(rows) {
  const d = dialog({ title: plural("share.refused", rows.length, { n: n(rows.length) }), body: [el("p", { className: "quiet" }, t("share.refusedText")), el("div", { className: "plain" }, table([t("share.person"), t("share.copy"), t("plan.reason")], rows.map(r => [{ name: r.who }, { note: r.path }, { note: r.why }]), t("share.last")))],
    actions: [button(t("plan.done"), () => d.close(), { primary: true })] });
  d.classList.add("roomy");
}

// Ready to use the new account: what is left to do, in order, each with its own way to do it.
function lastSteps(v, passed, more) {
  const p = v.progress, step = (kind, title, text, act) => el("li", {}, el("div", { className: `state ${kind} grow` }, el("span", { className: "dot", ariaHidden: "true" }), el("div", {}, el("strong", {}, title), el("br"), el("span", { className: "quiet" }, text))), act ?? "");
  // Scan again, then plan only what is new or changed since this run. The new plan needs its own yes.
  const changes = button(t("last.look"), ev => busy(ev.currentTarget, async () => { S.trying = undefined; await go("inventory", { rescan: "fresh", then: "changes" }); }), { disabled: S.running || p.done !== p.total });
  return el("section", { className: "last" }, el("h2", {}, t("last.title")), el("ul", { className: "lines box steps" },
    step("quiet", t("last.changes"), t("last.changesText", { from: v.source }), changes),
    p.shares_left ? step("pending", t("last.access"), plural("move.sharesLeft", p.shares_left, { n: n(p.shares_left), to: v.dest }), button(t("move.removeAccess"), ev => busy(ev.currentTarget, async () => { await call("remove_access"); go("verify", { focus: false }); }), { disabled: S.running })) : step("ok", t("last.noAccess"), t("last.noAccessText", { to: v.dest })),
    p.access_left ? step("pending", t("share.last"), plural("share.left", p.access_left, { n: n(p.access_left) }), button(t("share.now"), ev => busy(ev.currentTarget, async () => {
      const refused = await call("share_again");
      await go("verify", { focus: false });
      if (refused.length) noAccess(refused);
    }), { disabled: S.running })) : "",
    step("quiet", t("last.cleanup"), t("cleanup.askText"), button(t("cleanup.review"), () => go("cleanup"), { disabled: !passed })),
    more ? step("quiet", t("pairs.last"), t("pairs.lastText", { n: n(more) }), button(t("pairs.open"), () => go("pairs"))) : ""));
}

export default {
  async render(main) {
    if (!S.running) await openDraft();
    if (storageRuns() || (!S.running && route() === "storage")) return storageVerify(main);
    const v = await quiet("job_view", { filter: "unchecked", query: "", offset: 0, limit: 200 }).catch(() => null);
    const wrong = v?.progress.mismatch ? await mismatches(v) : [];
    const list = await quiet("pair_progress").catch(() => null), more = list?.lines.length > 1 ? list.lines.filter(l => l.state !== "verified").length : 0;
    if (!main.isConnected) return;
    if (!v || !(v.progress.done || wrong.length)) {
      main.append(head(t("nav.verify")), notice(t("verify.nothing"), "", button(t("plan.openMove"), () => go("move"))));
      return;
    }
    S.job = v;
    const sum = key => v.groups.reduce((s, g) => s + g[key], 0);
    const passed = sum("verified"), failed = sum("failed"), p = v.progress;
    const all = passed && !v.matched && !failed && p.done === p.total;
    const status = el("p", { role: "status", className: "quiet" });
    const run = button(t(passed ? "verify.again" : "verify.check"), ev => busy(ev.currentTarget, async () => {
      status.textContent = t("verify.checking");
      await call("verify");
      if (main.isConnected) go("verify", { focus: false });
    }), { primary: !all && !wrong.length, disabled: S.running });
    main.append(head(jobName(v), null, null, run, button(t("report.save"), ev => saveReport(ev.currentTarget), { primary: !!all })), status);
    // One sentence first: is it all there?
    main.append(all ? el("p", { className: "state ok result" }, el("span", { className: "dot", ariaHidden: "true" }), el("span", {}, el("strong", {}, plural("verify.all", passed, { n: n(passed), to: v.dest })), el("br"), el("span", { className: "quiet" }, t(sum("transfer") ? "verify.unchangedCopies" : "verify.unchanged"))))
      : wrong.length ? "" : failed ? alertBox("bad", plural("verify.failed", failed, { n: n(failed), total: n(p.total) }), t("verify.failedText"), button(t("verify.see"), () => go("move", { filter: "failed" })))
        : alertBox("pending", passed ? plural("verify.some", v.matched, { n: n(v.matched), total: n(p.total) }) : t("verify.notYet"), t(passed ? "verify.someText" : "verify.notYetText")));
    main.append(...wrong);
    if (wrong.length) main.append(el("div", { className: "sectionhead" }, el("h2", {}, t("verify.byFolder"))));
    main.append(el("div", { className: "plain" }, table([t("plan.folder"), `#${t("scan.items")}`, `#${t("verify.checked")}`, `#${t("verify.google")}`, t("verify.result")],
      v.groups.map(g => [{ name: g.name }, { num: n(g.items - g.skipped) }, { num: n(g.verified) }, { num: n(g.unhashed) }, outcome(g)]), t("verify.byFolder"))));
    // Drive keeps no checksum for its own formats. Say what was checked instead.
    const google = p.no_checksum || sum("unhashed");
    if (google) main.append(el("p", { className: "quiet small prose" }, plural("verify.googleNote", google, { n: n(google) })));
    if (v.rows.length && passed) main.append(el("div", { className: "sectionhead" }, el("h2", {}, t("verify.look"))), el("div", { className: "plain" },
      rowsTable(v.rows, "verify.look")));
    main.append(lastSteps(v, passed, more));
  },
};
