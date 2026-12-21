// 5. Move: progress you can trust, a filtered ledger, pause/resume and retries.
import { $, el, button, chip, call, quiet, busy, head, notice, table, listen, n, say } from "../ui.js";
import { S } from "../state.js";
import { go, currentScreen, refreshChrome } from "../app.js";
import { eta, speed, stalledFor } from "../eta.js";
import { askToNotify } from "../notify.js";
import { plural } from "../strings.js";

const PAGE = 50;
let filter = "all", query = "", offset = 0, lastNotes = [], failure = null, refreshTimer;
// Google's daily copy limit: when the window reopens (ms) and the timer that starts again then.
let resumeAt = null, resumeTimer, resumedFrom = 0;

export const STATUS = {
  pending: ["quiet", "Queued"], shared: ["pending", "Offered to B"], moved: ["info", "In B"], placed: ["ok", "Done"],
  verified: ["ok", "Verified"], skipped: ["quiet", "Stays in A"], failed: ["bad", "Failed"], waiting: ["pending", "Held"],
};
export const statusChip = s => chip(...(STATUS[s] ?? ["quiet", s]));

listen("progress", ({ payload }) => {
  S.progress = payload;
  if (currentScreen() === "move") paintProgress();
  clearTimeout(refreshTimer);
  refreshTimer = setTimeout(() => currentScreen() === "move" && loadLedger(), 1000);
});
listen("finished", ({ payload }) => {
  S.running = false;
  S.progress = payload.progress;
  lastNotes = payload.notes;
  const p = payload.progress;
  say(p.done === p.total ? "Transfer finished. Verify the results." : "Move paused. The checkpoint is saved.");
  if (currentScreen() === "move") go("move", { focus: false });
});
listen("failed", ({ payload }) => {
  S.running = false;
  failure = String(payload);
  if (currentScreen() === "move") go("move", { focus: false });
});
listen("paused-until", ({ payload }) => {
  S.running = false;
  failure = String(payload.message);
  // A minute of slack so the first copy after the wait is inside the new window.
  resumeAt = (Number(payload.until) + 60) * 1000;
  clearTimeout(resumeTimer);
  resumeTimer = setTimeout(autoResume, Math.max(0, resumeAt - Date.now()));
  say(`Paused at Google's daily copy limit. Starts again at ${localTime(resumeAt)}.`);
  if (currentScreen() === "move") go("move", { focus: false });
});

const localTime = ms => new Date(ms).toLocaleString([], { weekday: "short", hour: "2-digit", minute: "2-digit" });

async function autoResume() {
  if (resumeAt === null || S.running) return;
  resumeAt = null;
  try { await startOrResume(null); } catch (e) { failure = String(e); if (currentScreen() === "move") go("move", { focus: false }); }
}

function cancelAutoResume() {
  clearTimeout(resumeTimer);
  resumeAt = null;
  say("It won't start again by itself. Resume when you are ready.");
  if (currentScreen() === "move") go("move", { focus: false });
}

// Keeps "time left" and "waiting on" current between progress events. Reads window state only.
setInterval(() => { if (S.running && currentScreen() === "move") paintProgress(); }, 15000);

function paintProgress() {
  const p = S.progress, box = $("#progressbox");
  if (!p || !box) return;
  const pct = p.total ? (p.done / p.total) * 100 : 0;
  $("#prog-count").textContent = `${n(p.done)} / ${n(p.total)} items`;
  $("#prog-pct").textContent = `${pct.toFixed(1)}%`;
  const bar = $("#prog-bar");
  bar.setAttribute("aria-valuenow", Math.round(pct));
  bar.setAttribute("aria-valuetext", `${n(p.done)} of ${n(p.total)} items`);
  bar.firstChild.style.width = `${pct}%`;
  $("#prog-failed").textContent = n(p.failed);
  $("#prog-waiting").textContent = n(p.waiting);
  $("#prog-current").textContent = p.current || "—";
  const rate = speed();
  $("#prog-speed").textContent = S.running && rate ? `${rate < 9.95 ? rate.toFixed(1) : Math.round(rate)} items/min` : "—";
  $("#prog-eta").textContent = S.running ? (eta() || "Measuring time left…") : "";
  // What the run waits on, in words, so a quiet bar never looks like a hang.
  const stuck = stalledFor();
  $("#prog-wait").textContent = !S.running ? "" : p.waiting ? `Waiting on you: ${n(p.waiting)} held for approval.`
    : stuck >= 60 ? `No item finished for ${Math.floor(stuck / 60)} min. Google may be slowing requests (E-108); it retries by itself.`
      : resumedFrom ? `Resumed from item ${n(resumedFrom)}; the ${n(resumedFrom - 1)} before it were already done.` : "";
}

async function loadLedger() {
  const holder = $("#ledger");
  if (!holder) return;
  const v = await quiet("job_view", { filter, query, offset, limit: PAGE }).catch(() => null);
  if (!v || !holder.isConnected) return;
  S.job = v;
  S.approvalsWaiting = v.progress.waiting;
  refreshChrome();
  if (!S.progress) { S.progress = v.progress; paintProgress(); }
  const rows = v.rows.map(r => [{ name: r.path }, "Drive", { num: r.size }, statusChip(r.status), { note: r.note ?? "" }]);
  holder.replaceChildren(
    rows.length ? table(["Item", "Service", "#Size", "Status", "Note"], rows, "Move ledger") : el("p", { className: "empty" }, filter === "all" && !query ? "No items in this move." : "No items match these filters."),
    el("div", { className: "boxfoot" },
      el("span", { className: "mono quiet" }, v.matched ? `${n(offset + 1)}–${n(Math.min(offset + PAGE, v.matched))} of ${n(v.matched)}` : ""),
      el("div", { className: "actions" },
        button("Previous", () => { offset = Math.max(0, offset - PAGE); loadLedger(); }, { disabled: offset === 0 }),
        button("Next", () => { offset += PAGE; loadLedger(); }, { disabled: offset + PAGE >= v.matched }))));
}

/** Start the plan the person approved in the chat, without leaving it. */
export async function startApproved(plan) {
  failure = null;
  S.progress = null;
  await call("start_move", { plan });
  S.running = true;
  S.job = await quiet("job_view", { filter: "all", query: "", offset: 0, limit: 1 }).catch(() => null);
}
export const pauseMove = async () => { await call("stop_move"); say("Pausing after in-flight calls finish…"); };
export const resumeMove = async () => { failure = null; await call("start_move", { plan: S.job?.id }); S.running = true; };

async function startOrResume(btn) {
  askToNotify();
  const run = async () => {
    failure = null;
    clearTimeout(resumeTimer);
    resumeAt = null;
    const p = S.progress ?? S.job?.progress;
    resumedFrom = p && p.done > 0 && p.done < p.total ? p.done + 1 : 0;
    await call("start_move", { plan: S.job?.id });
    S.running = true;
    go("move", { focus: false });
  };
  if (btn) await busy(btn, run); else await run();
}

export default {
  async render(main, opts = {}) {
    if (opts.start && !S.running) { try { failure = null; await call("start_move", { plan: opts.plan }); S.running = true; } catch (e) { failure = String(e); } }
    if (!S.job?.id && !S.running) {
      const v = await quiet("job_view", { filter: "all", query: "", offset: 0, limit: 1 }).catch(() => null);
      if (v) S.job = v;
    }
    if (!S.job?.id) {
      main.append(head("Move", chip("quiet", "Not started")), notice("No move started. Review your plan first.", "", button("Open plan", () => go("plan"))));
      return;
    }
    const p = S.progress ?? S.job.progress;
    const complete = !S.running && p && p.total && p.done === p.total;
    const state = S.running ? chip("info", "In progress") : complete ? chip("ok", "Complete") : chip("pending", "Paused");
    const pause = S.running
      ? button("Pause move", async ev => busy(ev.currentTarget, async () => { await call("stop_move"); say("Pausing after in-flight calls finish…"); }), { primary: true })
      : complete ? button("Verify results", () => go("verify"), { primary: true })
        : button("Resume move", ev => startOrResume(ev.currentTarget), { primary: true });
    pause.id = "pause-resume";
    main.append(head("Move", state, [el("b", {}, "A"), S.job.source ?? S.accounts.source?.email ?? "", "→", el("b", {}, "B"), S.job.dest ?? S.accounts.dest?.email ?? ""],
      button("Log", () => go("log")), pause));

    main.append(el("div", { className: "progressbox", id: "progressbox" },
      el("div", { className: "row" }, el("span", { className: "big grow", id: "prog-count", style: "text-align:left" }), el("span", { className: "big", id: "prog-pct" })),
      el("div", { className: "track", id: "prog-bar", role: "progressbar", ariaLabel: "Items completed", "aria-valuemin": 0, "aria-valuemax": 100 }, el("div", { className: "fill" })),
      el("div", { className: "stats small" },
        el("span", {}, "Failed ", el("b", { className: "mono", id: "prog-failed" })),
        el("span", {}, "Held for approval ", el("b", { className: "mono", id: "prog-waiting" })),
        el("span", {}, "Speed ", el("b", { className: "mono", id: "prog-speed" })),
        el("span", {}, el("b", { className: "mono", id: "prog-eta" })),
        el("span", { className: "grow", style: "text-align:right" }, "Now ", el("span", { className: "mono", id: "prog-current" })))));
    main.append(el("p", { className: "quiet small", id: "prog-wait", role: "status" }));
    S.progress = p;
    paintProgress();

    if (failure && resumeAt !== null) {
      main.append(notice(`${failure}\nStarts again by itself at ${localTime(resumeAt)} while SwytchDrive stays open.`, "warn",
        button("Don't start by itself", cancelAutoResume)));
    } else if (failure) main.append(notice(failure, "error", button("Retry", ev => startOrResume(ev.currentTarget))));
    if (complete) main.append(notice("Transfer finished. Verify the results before you rely on B.", ""));
    if (complete && p.shares_left > 0) main.append(notice(plural("move.sharesLeft", p.shares_left, { n: n(p.shares_left) }), "warn"));
    else if (!S.running && p.failed + p.waiting > 0) main.append(notice(`${n(p.failed + p.waiting)} items still need review. Your originals in A are unchanged.`, "warn"));
    if (lastNotes.length && !S.running) main.append(el("details", { className: "notice" }, el("summary", {}, `${lastNotes.length} notes from the last run`), el("ul", {}, ...lastNotes.map(t => el("li", { className: "small" }, t)))));

    const filters = el("div", { className: "filtergroup", role: "group", ariaLabel: "Filter items" },
      ...[["all", "All"], ["done", "Done"], ["waiting", "Held"], ["failed", "Failed"]].map(([v, label]) => {
        const b = el("button", { type: "button", ariaPressed: String(filter === v) }, label);
        b.onclick = () => { filter = v; offset = 0; go("move", { focus: false }); };
        return b;
      }));
    const search = el("input", { type: "search", placeholder: "Search name or ID", value: query, ariaLabel: "Search name or ID" });
    search.onchange = () => { query = search.value.trim(); offset = 0; loadLedger(); };
    const retry = button(`Retry ${n(p.failed)} failed`, ev => startOrResume(ev.currentTarget), { disabled: S.running || !p.failed });
    retry.id = "retry-failed";
    main.append(el("div", { className: "box" },
      el("div", { className: "boxhead" }, el("h2", {}, "Items"), el("div", { className: "row" }, search, filters)),
      el("div", { id: "ledger" }, el("p", { className: "empty quiet" }, "Loading items from this device…")),
      el("div", { className: "boxfoot" }, button(`Review ${n(p.waiting)} held`, () => go("approvals"), { disabled: !p.waiting }), retry)));
    loadLedger();
  },
};
