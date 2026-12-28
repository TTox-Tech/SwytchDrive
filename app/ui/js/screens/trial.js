// Try a few files first: copied, checked, and listed before the full move starts (F-209).
import { el, button, head, quiet, table, listen, n } from "../ui.js";
import { S } from "../state.js";
import { go, currentScreen } from "../app.js";
import { jobName, splitPath, statusChip } from "./move.js";
import { alertBox } from "./plan.js";
import { problem, problemCell } from "../problem.js";
import { t } from "../strings.js";

export const TRY = 20;
/** Is a test what runs, or what ran last? What this window started wins over the saved job. */
export const testing = () => S.trying ?? !!S.job?.progress.trial_total;

const paint = p => {
  const bar = document.getElementById("try-bar");
  if (!bar) return;
  bar.setAttribute("aria-valuemax", p.trial_total || TRY);
  bar.setAttribute("aria-valuenow", p.trial_done);
  bar.firstChild.style.width = `${(p.trial_done / (p.trial_total || TRY)) * 100}%`;
  document.getElementById("try-count").textContent = p.trial_total && p.trial_done === p.trial_total ? t("try.checking") : t("move.count", { done: n(p.trial_done), total: n(p.trial_total || TRY) });
};
listen("progress", ({ payload: p }) => currentScreen() === "move" && testing() && paint(p));

const words = r => t(r.checksum ? "try.matches" : "try.opens");

export async function trialPage(main, failure, again) {
  const v = await quiet("job_view", { filter: "trial", query: "", offset: 0, limit: 100 }).catch(() => null);
  if (!v || !main.isConnected) return;
  S.job = v;
  const total = v.rows.length, right = v.rows.filter(r => r.status === "verified").length, wrong = v.rows.filter(r => ["mismatch", "failed", "waiting"].includes(r.status)).length;
  const full = button(t("try.full"), () => { S.trying = false; S.job = S.progress = null; go("move", { start: true, plan: v.id }); }, { primary: right === total });
  if (S.running) {
    main.append(head(jobName(v), null, null), el("section", { className: "progress", ariaLabel: t("move.progress") }, el("div", { className: "moveline" }, el("strong", {}, t("try.running", { n: n(total || TRY) })), el("span", { id: "try-count", className: "quiet" })),
      el("div", { id: "try-bar", className: "track", role: "progressbar", ariaLabel: t("move.progress"), "aria-valuemin": 0 }, el("div", { className: "fill" }))));
    paint(S.progress ?? v.progress);
    return;
  }
  main.append(head(jobName(v)), failure ? alertBox("bad", t("move.stopped"), problem(failure), button(t("move.tryAgain"), again))
    : right === total ? alertBox("ok", t("try.right", { n: n(total) }), t("try.rightText", { to: v.dest }), full)
      : wrong ? alertBox("bad", t("try.wrong", { n: n(total - right), total: n(total) }), t("try.wrongText"), button(t("try.change"), () => go("plan")), full)
        : alertBox("pending", t("try.paused"), t("try.pausedText", { done: n(right), total: n(total) }), button(t("try.goOn"), again, { primary: true })));
  if (total) main.append(el("div", { className: "plain" }, table([t("scan.name"), t("move.folder"), `#${t("scan.size")}`, t("verify.result")], v.rows.map(r => {
    const [name, folder] = splitPath(r.path);
    return [{ name }, { note: folder }, { num: r.size }, r.status === "verified" ? statusChip("verified", words(r)) : r.note ? { note: problemCell(r.note) } : statusChip(r.status)];
  }), t("try.list"))));
}
