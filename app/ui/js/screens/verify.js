// 6. Verify: evidence per folder. Ownership by ID, checksums where Google gives one, never size alone.
import { el, button, chip, call, quiet, busy, head, metrics, notice, table, n } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { statusChip } from "./move.js";

function evidence(g) {
  const parts = [];
  if (g.transfer) parts.push("Same ID, B owns");
  if (g.copy - g.unhashed > 0) parts.push(`${n(g.copy - g.unhashed)} checksums`);
  if (g.unhashed) parts.push(`${n(g.unhashed)} no checksum`);
  return parts.join(" · ") || "Nothing to check";
}
function outcome(g) {
  const moving = g.items - g.skipped;
  if (!moving) return chip("quiet", "Stays in A");
  if (g.failed) return chip("bad", `${n(g.failed)} failed`);
  if (g.verified === moving && g.unhashed) return chip("pending", "Owner only");
  if (g.verified === moving) return chip("ok", "Passed");
  if (g.waiting) return chip("pending", `${n(g.waiting)} held`);
  return chip("pending", `${n(moving - g.verified)} pending`);
}

export default {
  hint: "Your originals stay in A. Cleanup is optional, off by default, and asks for each group.",
  async render(main) {
    const v = await quiet("job_view", { filter: "unchecked", query: "", offset: 0, limit: 200 }).catch(() => null);
    if (!v || !v.progress.done) {
      main.append(head("Verify results", chip("quiet", "Nothing yet")), notice("No completed items to verify.", "", button("Open move", () => go("move"))));
      return;
    }
    S.job = v;
    const passed = v.groups.reduce((s, g) => s + g.verified, 0);
    const failed = v.groups.reduce((s, g) => s + g.failed, 0);
    const unchecked = v.rows.filter(r => r.status === "placed");
    const run = button(passed ? "Verify again" : "Check B now", async ev => busy(ev.currentTarget, async () => {
      status.textContent = "Comparing B with the plan. Reading from B only…";
      await call("verify");
      go("verify", { focus: false });
    }), { primary: true, disabled: S.running });
    const status = el("p", { role: "status", className: "quiet" });
    main.append(head("Verify results", passed && !v.matched && !failed && v.progress.done === v.progress.total ? chip("ok", "Checked") : chip("pending", "Needs a check"), [el("b", {}, "B"), v.dest],
      button("Export report", () => go("log")), run), status);
    main.append(metrics([["Passed", n(passed)], ["Not passed yet", n(v.matched)], ["Failed", n(failed)], ["Held", n(v.progress.waiting)]]));
    main.append(el("div", { className: "box" },
      el("div", { className: "boxhead" }, el("h2", {}, "By folder")),
      table(["Folder or file", "#Items", "#Verified", "Evidence", "Outcome"], v.groups.map(g => [{ name: g.name }, { num: n(g.items - g.skipped) }, { num: n(g.verified) }, evidence(g), outcome(g)]), "Verification by folder")));
    if (unchecked.length) {
      main.append(el("div", { className: "box", style: "margin-top:16px" },
        el("div", { className: "boxhead" }, el("h2", {}, "Not passed yet"), el("span", { className: "sub" }, "A note means the last check found a difference")),
        table(["Item", "#Size", "Status", "Why"], unchecked.slice(0, 50).map(r => [{ name: r.path }, { num: r.size }, statusChip(r.status), { note: r.note ?? "Not checked yet" }]))));
    }
    const unhashed = v.groups.reduce((s, g) => s + g.unhashed, 0);
    if (unhashed) main.append(notice(`${n(unhashed)} copies have no checksum from Google (Docs, Sheets and similar). B owns them, but their content can't be compared byte for byte. Keep those originals.`, "warn"));
    main.append(notice("Cleanup is optional and off by default. Review each group before moving originals to Trash.", ""));
  },
};
