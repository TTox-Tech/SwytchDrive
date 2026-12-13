// 8. Audit log: what each item asked for and what happened. Export is redacted (no names, no tokens).
import { el, button, chip, call, quiet, busy, head, notice, table, n } from "../ui.js";
import { go } from "../app.js";
import { statusChip } from "./move.js";

const PAGE = 50;
let filter = "all", query = "", offset = 0;
const TOOL = { transfer: "drive.permissions (ownership)", copy: "drive.files.copy", skip: "policy.evaluate" };

export default {
  hint: "Read from this device's encrypted job journal.",
  async render(main) {
    const rerender = () => go("log", { focus: false });
    const v = await quiet("job_view", { filter, query, offset, limit: PAGE }).catch(() => null);
    const out = el("p", { role: "status" });
    const exp = button("Export audit log", async ev => busy(ev.currentTarget, async () => {
      out.textContent = "Preparing a redacted export…";
      try {
        const r = await call("export_audit", { filter });
        out.textContent = `Saved ${n(r.count)} redacted events to ${r.path}`;
      } catch { out.textContent = "Couldn't write the export. Check the local data folder in Settings."; }
    }), { primary: true, disabled: !v });
    main.append(head("Audit log", v ? el("span", { className: "mono tag" }, `SD-${v.id.slice(0, 6).toUpperCase()}`) : null, null, exp), out);
    if (!v) { main.append(notice("No calls recorded for this move.", "")); return; }

    const search = el("input", { type: "search", placeholder: "Search item or ID", value: query, ariaLabel: "Search item or ID" });
    search.onchange = () => { query = search.value.trim(); offset = 0; rerender(); };
    const decision = el("select", { ariaLabel: "Outcome" }, ...[["all", "All outcomes"], ["done", "Done"], ["waiting", "Held"], ["failed", "Failed"], ["skipped", "Excluded by plan"]].map(([val, label]) => el("option", { value: val, selected: filter === val }, label)));
    decision.onchange = () => { filter = decision.value; offset = 0; rerender(); };
    const rows = v.rows.map(r => [el("code", {}, r.id), { name: r.path }, TOOL[r.action] ?? r.action, r.action === "skip" ? chip("quiet", "Excluded by plan") : statusChip(r.status), { note: r.note ?? "" }]);
    main.append(el("div", { className: "box" },
      el("div", { className: "boxhead" }, el("div", { className: "row grow" }, search, decision)),
      rows.length ? table(["Item ID", "Item", "Tool", "Result", "Note"], rows, "Audit log") : el("p", { className: "empty" }, "No events match these filters. ", button("Clear filters", () => { filter = "all"; query = ""; rerender(); }, { flat: true })),
      el("div", { className: "boxfoot" },
        button("Previous", () => { offset = Math.max(0, offset - PAGE); rerender(); }, { disabled: offset === 0 }),
        el("span", { className: "mono quiet" }, v.matched ? `${n(offset + 1)}–${n(Math.min(offset + PAGE, v.matched))} of ${n(v.matched)}` : "0"),
        button("Next", () => { offset += PAGE; rerender(); }, { disabled: offset + PAGE >= v.matched }))));
    main.append(notice("One row per item, with its latest outcome. Per-call times and Swytchcode decision IDs come in the next version.", ""));
  },
};
