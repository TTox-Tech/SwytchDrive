// What a move waits on, listed under Move: calls a Swytchcode policy held, and files whose new
// owner has to accept them. Each has one decision.
import { el, button, call, quiet, busy, table, dialog, n } from "../ui.js";
import { S } from "../state.js";
import { go, refreshChrome } from "../app.js";
import { splitPath, statusChip } from "./move.js";
import { showProblem } from "../problem.js";
import { t, plural } from "../strings.js";

const rowsOf = rows => rows.map(r => { const [name, folder] = splitPath(r.path); return [{ name }, { note: folder }, r]; });

export async function needsYou(main) {
  const hold = el("div", { className: "needs" }, el("p", { className: "quiet", role: "status" }, t("move.loading")));
  main.append(hold);
  const [v, info, review] = await Promise.all([
    quiet("job_view", { filter: "waiting", query: "", offset: 0, limit: 500 }).catch(() => null),
    quiet("settings_info").catch(() => ({ telegram: false })),
    quiet("ownership_review").catch(() => null)]);
  if (!hold.isConnected) return;
  // Files waiting only for their new owner have their own card.
  const offered = new Set((review?.rows ?? []).map(r => r.item));
  const held = (v?.rows ?? []).filter(r => !offered.has(r.id));
  S.approvalsWaiting = v?.matched ?? 0;
  refreshChrome();
  hold.replaceChildren(...[held.length ? heldCard(v, held, info) : null, review ? ownerCard(review) : null].filter(Boolean));
  if (!hold.childElementCount) hold.append(el("p", { className: "empty quiet" }, t("needs.none")));
}

function heldCard(v, held, info) {
  const retry = button(plural("needs.retry", held.length, { n: n(held.length) }), ev => busy(ev.currentTarget, async () => {
    await call("start_move", { plan: v.id });
    S.running = true;
    go("move");
  }), { primary: true, disabled: S.running });
  return el("section", { className: "box", ariaLabel: t("needs.held") }, el("div", { className: "boxhead" },
    el("div", {}, el("h2", {}, plural("needs.heldTitle", held.length, { n: n(held.length) })), el("small", {}, t(info.telegram ? "needs.heldTelegram" : "needs.heldSwytchcode"))), retry),
    table([t("scan.name"), t("move.folder"), t("needs.why"), t("scan.status")], rowsOf(held.slice(0, 100)).map(([a, b, r]) => [a, b, { note: r.note ?? "" }, statusChip(r.status)]), t("needs.held")));
}

// The new owner accepts the exact list in one decision. If the list changes meanwhile (a new offer,
// a withdrawn one), its review id changes and the app refuses the accept.
function ownerCard(rv) {
  const k = rv.rows.length, out = el("p", { role: "status", className: "small" });
  const accept = () => {
    const yes = button(plural("needs.accept", k, { n: n(k) }), ev => busy(ev.currentTarget, async () => {
      try {
        const done = await call("accept_ownership", { review: rv.id });
        d.close();
        out.textContent = plural("needs.accepted", done, { n: n(done) });
        setTimeout(() => out.isConnected && go("move", { focus: false }), 1500);
      } catch (e) { d.close(); showProblem(out, e); }
    }), { primary: true });
    const d = dialog({ title: plural("needs.acceptTitle", k, { n: n(k), to: rv.actor }), body: [el("p", {}, plural("needs.acceptText", k, { n: n(k), to: rv.actor, from: rv.source })), el("p", { className: "quiet" }, t("needs.notNowText", { from: rv.source }))],
      actions: [button(t("needs.notNow"), () => d.close()), yes] });
  };
  return el("section", { className: "box", ariaLabel: t("needs.owner") }, el("div", { className: "boxhead" },
    el("div", {}, el("h2", {}, plural("needs.ownerTitle", k, { n: n(k) })), el("small", {}, t("needs.ownerText", { to: rv.actor, from: rv.source }))),
    button(plural("needs.accept", k, { n: n(k) }), accept, { primary: true })),
    table([t("scan.name"), t("move.folder"), t("scan.status")], rowsOf(rv.rows).map(([a, b]) => [a, b, statusChip("shared")]), t("needs.owner")),
    el("div", { className: "boxfoot" }, out, el("small", { className: "mono" }, t("needs.review", { id: rv.id }))));
}
