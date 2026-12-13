// 7. Approvals: calls Swytchcode held for a human. Cleanup lives here too, and is off in v1.
import { el, button, chip, call, quiet, busy, head, notice, table, dialog, n, plural } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";

let tab = "ownership";

export default {
  hint: "No keyboard shortcut can approve. Changed calls need a new review.",
  async render(main, opts = {}) {
    if (opts.tab) tab = opts.tab;
    const rerender = () => go("approvals", { focus: false });
    const [v, info, rv] = await Promise.all([
      quiet("job_view", { filter: "waiting", query: "", offset: 0, limit: 500 }).catch(() => null),
      quiet("settings_info").catch(() => ({ telegram: false })),
      quiet("ownership_review").catch(() => null),
    ]);
    // Rows waiting only on B's review are shown in B's review, not as held calls.
    const reviewIds = new Set((rv?.rows ?? []).map(r => r.item));
    const held = (v?.rows ?? []).filter(r => !reviewIds.has(r.id));
    S.approvalsWaiting = v?.matched ?? 0;
    main.append(head("Approvals", held.length || rv ? chip("pending", "Requires approval") : chip("ok", "Nothing waiting"), null, button("Audit log", () => go("log"))));
    main.append(el("div", { className: "tabset", role: "group", ariaLabel: "Phase" },
      ...[["ownership", `Ownership / ${n(v?.matched ?? 0)}`], ["cleanup", "Cleanup / 0"]].map(([id, label]) => {
        const b = el("button", { type: "button", ariaPressed: String(tab === id) }, label);
        b.onclick = () => { tab = id; rerender(); };
        return b;
      })));

    if (tab === "cleanup") {
      main.append(notice("Cleanup isn't part of this version. Every original stays in A, and SwytchDrive's rules block trash and delete calls.", "", button("View rules", () => go("settings", { tab: "rules" }))));
      return;
    }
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
      await call("start_move");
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
