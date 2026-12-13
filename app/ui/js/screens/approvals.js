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
    const [v, info] = await Promise.all([
      quiet("job_view", { filter: "waiting", query: "", offset: 0, limit: 500 }).catch(() => null),
      quiet("settings_info").catch(() => ({ telegram: false })),
    ]);
    const held = v?.rows ?? [];
    S.approvalsWaiting = v?.matched ?? 0;
    main.append(head("Approvals", held.length ? chip("pending", "Requires approval") : chip("ok", "Nothing waiting"), null, button("Audit log", () => go("log"))));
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
    if (!held.length) { main.append(notice("No requests need your decision.", "")); return; }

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
