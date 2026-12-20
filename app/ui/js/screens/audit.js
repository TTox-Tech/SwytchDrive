// 8. Audit log: what each item asked for and what happened. Export is redacted (no names, no tokens).
import { el, button, chip, call, quiet, busy, head, notice, table, n } from "../ui.js";
import { go } from "../app.js";
import { statusChip } from "./move.js";

const PAGE = 50;
let filter = "all", query = "", offset = 0, view = "calls", dec = "all", coff = 0;
const TOOL = { transfer: "drive.permissions (ownership)", copy: "drive.files.copy", skip: "policy.evaluate" };

export default {
  hint: "Read from this device's encrypted job journal.",
  async render(main) {
    const rerender = () => go("log", { focus: false });
    const tabs = el("div", { className: "tabset", role: "group", ariaLabel: "View" },
      ...[["calls", "Calls"], ["items", "Items"]].map(([id, label]) => {
        const b = el("button", { type: "button", ariaPressed: String(view === id) }, label);
        b.onclick = () => { view = id; rerender(); };
        return b;
      }));
    if (view === "calls") return renderCalls(main, tabs, rerender);
    const v = await quiet("job_view", { filter, query, offset, limit: PAGE }).catch(() => null);
    const out = el("p", { role: "status" });
    const exp = button("Export audit log", async ev => busy(ev.currentTarget, async () => {
      out.textContent = "Preparing a redacted export…";
      try {
        const r = await call("export_audit", { filter });
        out.textContent = `Saved ${n(r.count)} redacted events to ${r.path}`;
      } catch { out.textContent = "Couldn't write the export. Check the local data folder in Settings."; }
    }), { primary: true, disabled: !v });
    main.append(head("Audit log", v ? el("span", { className: "mono tag" }, `SD-${v.id.slice(0, 6).toUpperCase()}`) : null, null, exp), tabs, out);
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
    main.append(notice("One row per item, with its latest outcome. Calls shows every Swytchcode call.", ""));
  },
};

const RESULT = { Succeeded: "ok", Failed: "bad", Held: "pending", "Not sent": "quiet", "Outcome unknown": "pending", "Blocked or withheld": "bad" };
const DECISION = { ALLOW: "ok", BLOCK: "bad", "REQUIRES APPROVAL": "pending", UNAVAILABLE: "quiet" };

// Every Swytchcode call, newest first, from the encrypted calls log. Ids only, never names.
async function renderCalls(main, tabs, rerender) {
  const v = await quiet("calls", { decision: dec, offset: coff, limit: PAGE }).catch(() => null);
  const out = el("p", { role: "status" });
  const exp = fmt => button(`Export ${fmt.toUpperCase()}`, async ev => busy(ev.currentTarget, async () => {
    out.textContent = "Preparing a redacted export…";
    try {
      const r = await call("export_calls", { format: fmt });
      out.textContent = `Saved ${n(r.count)} redacted calls to ${r.path}`;
    } catch { out.textContent = "Couldn't write the export. Check the local data folder in Settings."; }
  }), { primary: fmt === "csv", disabled: !v?.total });
  // F-107: each line carries the hash of the one before, so a removed or edited line shows.
  const check = button("Check integrity", async ev => busy(ev.currentTarget, async () => {
    out.textContent = "Checking the chain…";
    try {
      const i = await call("audit_integrity");
      const old = i.before_chain ? ` ${n(i.before_chain)} older lines predate the chain.` : "";
      const torn = i.unreadable ? ` ${n(i.unreadable)} unreadable (cut off by a crash).` : "";
      out.textContent = i.breaks.length
        ? `The chain breaks at line ${i.breaks.slice(0, 5).map(n).join(", ")}${i.breaks.length > 5 ? "…" : ""}: a line was removed, moved or edited.${old}${torn}`
        : `Intact: ${n(i.lines)} lines, none removed, moved or edited.${old}${torn}`;
      out.dataset.state = i.breaks.length ? "bad" : "ok";
    } catch (e) { out.textContent = String(e); }
  }), { disabled: !v?.total });
  main.append(head("Audit log", v ? el("span", { className: "mono tag" }, `${n(v.total)} calls`) : null, null, check, exp("jsonl"), exp("csv")), tabs, out);
  if (!v?.total) { main.append(notice("No calls recorded yet. Every Swytchcode call is logged here, with its policy decision.", "")); return; }
  const pick = el("select", { ariaLabel: "Decision" }, ...[["all", "All decisions"], ["ALLOW", "Allowed"], ["BLOCK", "Blocked"], ["REQUIRES APPROVAL", "Requires approval"], ["UNAVAILABLE", "Unavailable"]].map(([val, label]) => el("option", { value: val, selected: dec === val }, label)));
  pick.onchange = () => { dec = pick.value; coff = 0; rerender(); };
  const rows = v.rows.map(r => [el("span", { className: "mono" }, r.at.replace("T", " ").replace("Z", "")), r.actor, el("code", {}, r.tool), r.target ? el("code", {}, r.target) : "", chip(DECISION[r.decision] ?? "quiet", r.decision), chip(RESULT[r.result] ?? "quiet", r.code ? `${r.result} · ${r.code}` : r.result), { num: `${n(r.ms)} ms` }]);
  main.append(el("div", { className: "box" },
    el("div", { className: "boxhead" }, el("div", { className: "row grow" }, pick)),
    rows.length ? table(["Time UTC", "Actor", "Tool", "Target", "Decision", "Result", "#Time"], rows, "Calls") : el("p", { className: "empty" }, "No calls match. ", button("Show all", () => { dec = "all"; rerender(); }, { flat: true })),
    el("div", { className: "boxfoot" },
      button("Previous", () => { coff = Math.max(0, coff - PAGE); rerender(); }, { disabled: coff === 0 }),
      el("span", { className: "mono quiet" }, v.matched ? `${n(coff + 1)}–${n(Math.min(coff + PAGE, v.matched))} of ${n(v.matched)}` : "0"),
      button("Next", () => { coff += PAGE; rerender(); }, { disabled: coff + PAGE >= v.matched }))));
}
