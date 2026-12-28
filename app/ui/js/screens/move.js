// 4. Move: progress you can trust, every item, what needs you, pause, resume and retries.
import { $, el, button, chip, call, quiet, busy, head, notice, table, listen, dialog, n, say } from "../ui.js";
import { S } from "../state.js";
import { go, currentScreen, refreshChrome } from "../app.js";
import { eta, speed, stalledFor } from "../eta.js";
import { askToNotify } from "../notify.js";
import { problem, problemCell } from "../problem.js";
import { t, plural } from "../strings.js";
import { D, nameFrom, openDraft, route } from "../movedraft.js";
import { storageMove, storageRuns } from "./storage.js";
import { allowed, arm, armed, begin, byHand, clock, disarm, nextRun, onTime } from "../hours.js";
import { alertBox } from "./plan.js";
import { TRY, testing, trialPage } from "./trial.js";
import { needsYou } from "./needsyou.js";

const PAGE = 50;
let filter = "all", query = "", offset = 0, lastNotes = [], failure = null, refreshTimer;
// Google's daily copy limit: when the window reopens (ms) and the timer that starts again then.
let resumeAt = null, resumeTimer, resumedFrom = 0;

const KIND = { pending: "quiet", shared: "pending", moved: "info", placed: "ok", verified: "ok", mismatch: "bad", skipped: "quiet", failed: "bad", waiting: "pending" };
export const statusChip = (s, words) => chip(KIND[s] ?? "quiet", words ?? (KIND[s] ? t(`status.${s}`) : s));
export const splitPath = path => { const at = path.lastIndexOf("/"); return at < 0 ? [path, ""] : [path.slice(at + 1), path.slice(0, at).replaceAll("/", " / ")]; };
/** The name of the move in the job file: the person's own, or its folders and where they go. */
export const jobName = job => D.name && S.plan?.job === job.id ? D.name : nameFrom((job.groups ?? []).filter(g => g.items > g.skipped).map(g => g.name), job.dest ?? "");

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
  // The chat shows the result on its own card.
  if (currentScreen() !== "console" && !testing()) say(p.done === p.total ? t("move.finished") : t("move.pausedSaved"));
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
  arm({ kind: "drive", plan: S.job?.id, held: true, until: resumeAt });
  clearTimeout(resumeTimer);
  resumeTimer = setTimeout(autoResume, Math.max(0, resumeAt - Date.now()));
  say(t("move.limitSay", { at: localTime(resumeAt) }));
  if (currentScreen() === "move") go("move", { focus: false });
});

const localTime = ms => new Date(ms).toLocaleString([], { weekday: "short", hour: "2-digit", minute: "2-digit" });

async function autoResume() {
  if (resumeAt === null || S.running) return;
  resumeAt = null;
  if (!allowed()) { failure = null; return; }  // the hours start it later
  try { await startOrResume(null); } catch (e) { failure = String(e); if (currentScreen() === "move") go("move", { focus: false }); }
}

function cancelAutoResume() {
  clearTimeout(resumeTimer);
  resumeAt = null;
  disarm();
  say(t("move.noAuto"));
  if (currentScreen() === "move") go("move", { focus: false });
}

// Keeps "time left" and "waiting on" current between progress events. Reads window state only.
setInterval(() => { if (S.running && currentScreen() === "move") paintProgress(); }, 15000);

function paintProgress() {
  const p = S.progress, box = $("#progressbox");
  if (!p || !box) return;
  const pct = p.total ? (p.done / p.total) * 100 : 0;
  $("#prog-pct").textContent = `${Math.floor(pct)}%`;
  $("#prog-count").textContent = t("move.count", { done: n(p.done), total: n(p.total) });
  const bar = $("#prog-bar");
  bar.setAttribute("aria-valuenow", Math.round(pct));
  bar.setAttribute("aria-valuetext", t("move.count", { done: n(p.done), total: n(p.total) }));
  bar.firstChild.style.width = `${pct}%`;
  $("#prog-failed").textContent = n(p.failed);
  $("#prog-waiting").textContent = n(p.waiting);
  $("#prog-current").textContent = (S.running && p.current) || "—";
  const rate = speed();
  $("#prog-speed").textContent = !S.running ? "—" : rate ? t("move.rate", { n: rate < 9.95 ? rate.toFixed(1) : Math.round(rate) }) : t("move.measuring");
  $("#prog-eta").textContent = S.running ? eta() : p.done === p.total ? t("move.done") : t("move.paused");
  // What the run waits on, in words, so a quiet bar never looks like a hang.
  const stuck = stalledFor();
  $("#prog-wait").textContent = !S.running ? "" : p.waiting ? plural("move.waitsOnYou", p.waiting, { n: n(p.waiting) })
    : stuck >= 60 ? t("move.slow", { m: Math.floor(stuck / 60) }) : resumedFrom ? t("move.resumedFrom", { n: n(resumedFrom), before: n(resumedFrom - 1) }) : "";
}

export function itemDetail(r) {
  const [name, folder] = splitPath(r.path);
  const rows = [["scan.status", statusChip(r.status)], ["move.folder", folder || t("move.top")], r.action === "skip" ? null : ["scan.method", t(`method.${r.action}`)], ["scan.size", r.size],
    ["move.checksum", t(r.checksum ? "move.checksumYes" : "move.checksumNo")], r.note ? ["move.note", problem(r.note)] : null, ["move.itemId", el("code", {}, r.id)]].filter(Boolean);
  const d = dialog({ title: name, body: el("dl", { className: "compact" }, ...rows.map(([k, v]) => el("div", {}, el("dt", {}, t(k)), el("dd", {}, v)))), actions: [button(t("scan.close"), () => d.close())] });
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
  const failed = filter === "failed";
  const rows = v.rows.map(r => {
    const [name, folder] = splitPath(r.path);
    return [el("button", { type: "button", className: "link rowname", title: r.path, onclick: () => itemDetail(r) }, name), { note: folder }, ...(failed ? [{ note: problemCell(r.note) }] : [{ num: r.size }]), statusChip(r.status)];
  });
  const more = v.matched > PAGE ? el("div", { className: "underline" }, el("small", {}, t("move.page", { a: n(offset + 1), b: n(Math.min(offset + PAGE, v.matched)), n: n(v.matched) })),
    el("div", { className: "actions" }, button(t("move.prev"), () => { offset = Math.max(0, offset - PAGE); loadLedger(); }, { disabled: offset === 0 }), button(t("move.next"), () => { offset += PAGE; loadLedger(); }, { disabled: offset + PAGE >= v.matched }))) : "";
  holder.replaceChildren(rows.length ? table([t("scan.name"), t("move.folder"), failed ? t("move.what") : `#${t("scan.size")}`, t("scan.status")], rows, t("move.items")) : el("p", { className: "empty quiet" }, t(filter === "all" && !query ? "move.noItems" : "move.noMatch")), more);
}

/** Start the plan the person approved in the chat, without leaving it. */
export async function startApproved(plan) {
  failure = null;
  S.progress = null;
  S.trying = false;
  const started = await begin("drive", plan, async () => { await call("start_move", { plan }); S.running = true; });
  S.job = await quiet("job_view", { filter: "all", query: "", offset: 0, limit: 1 }).catch(() => null);
  return started;
}
export const pauseMove = async () => { disarm(); await call("stop_move"); say(t("move.pausing")); };
export const resumeMove = async () => { failure = null; await call("start_move", { plan: S.job?.id }); S.running = true; byHand("drive", S.job?.id); };

onTime("drive", async plan => {
  failure = null;
  resumeAt = null;
  clearTimeout(resumeTimer);
  await quiet("start_move", { plan });
  S.running = true;
  S.job = await quiet("job_view", { filter: "all", query: "", offset: 0, limit: 1 }).catch(() => S.job);
  if (currentScreen() === "move") go("move", { focus: false });
});
/** A started move that waits for its hours: when, and the way to drop it. */
export const waits = rerender => {
  const at = nextRun();
  return alertBox("pending", at ? t("hours.waits", { at: clock(at) }) : t("hours.never"), t("hours.waitsText"),
    button(t("hours.drop"), () => { disarm(); rerender(); }, { flat: true }));
};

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
    byHand("drive", S.job?.id);
    go("move", { focus: false });
  };
  if (btn) await busy(btn, run); else await run();
}

export default {
  async render(main, opts = {}) {
    if (!S.running) await openDraft();
    if (storageRuns() || (!S.running && !opts.start && route() === "storage")) return storageMove(main);
    if (opts.start && !S.running) { try { failure = null; S.progress = null; filter = "all"; const first = opts.first ?? null, now = first ? (_, __, run) => run() : begin;  // a test does not wait for the hours
      await now("drive", opts.plan, async () => { await call("start_move", { plan: opts.plan, first }); S.running = true; S.trying = !!first; }); if (first) S.job = null; } catch (e) { failure = String(e); } }
    if (!S.job?.id && !S.running) {
      const v = await quiet("job_view", { filter: "all", query: "", offset: 0, limit: 1 }).catch(() => null);
      if (v) S.job = v;
    }
    if (testing()) return trialPage(main, failure, () => go("move", { start: true, plan: S.job.id, first: TRY }));
    // A plan nobody started is not a paused move.
    const saved = S.job?.progress, held = !S.running && armed?.held && armed.kind === "drive" && armed.plan === S.job?.id && !failure, begun = held || S.running || failure || S.progress || S.job?.resumable || saved?.done || saved?.failed || saved?.waiting;
    if (!S.job?.id || !begun) {
      main.append(head(t("nav.move")), notice(t("move.none"), "", button(t("move.openPlan"), () => go("plan"))));
      return;
    }
    if (opts.filter) { filter = opts.filter; offset = 0; }
    const p = S.progress ?? saved ?? { done: 0, total: 0, failed: 0, waiting: 0 };
    const complete = !S.running && p.total && p.done + (p.mismatch ?? 0) === p.total;
    // Nothing left to try but the failures: say so instead of "paused".
    const onlyFailed = !S.running && p.failed > 0 && p.done + p.failed === p.total;
    const resume = label => button(label, ev => startOrResume(ev.currentTarget), { primary: true });
    const main_ = S.running ? button(t("chat.pause"), ev => busy(ev.currentTarget, pauseMove))
      : complete ? button(t("move.verify"), () => go("verify"), { primary: true }) : resume(onlyFailed ? plural("move.retry", p.failed, { n: n(p.failed) }) : t(held ? "hours.now" : "move.resume"));
    main_.id = onlyFailed ? "retry-failed" : "pause-resume";
    main.append(head(jobName(S.job), null, null, onlyFailed ? button(t("move.without"), () => go("verify")) : null, main_));

    if (held) main.append(waits(() => go("move", { focus: false })));
    if (failure && resumeAt !== null) main.append(alertBox("pending", t("move.limitTitle"), t("move.limitText", { at: localTime(resumeAt) }), button(t("move.noRestart"), cancelAutoResume, { flat: true })));
    else if (failure) main.append(alertBox("bad", t("move.stopped"), problem(failure), button(t("move.tryAgain"), ev => startOrResume(ev.currentTarget))));
    if (!S.running && p.shares_left > 0) main.append(alertBox("pending", plural("move.sharesLeft", p.shares_left, { n: n(p.shares_left), to: S.job.dest }), t("move.sharesText"),
      // Swytchcode needs the method that takes a share back; setup installs it, then the move finishes the job.
      button(t("move.removeAccess"), ev => busy(ev.currentTarget, async () => { await call("setup", { token: null, workspaceName: null }); await call("remove_access"); S.progress = S.job = null; go("move", { focus: false }); }))));

    const stat = (key, id) => el("div", {}, el("span", { className: "label" }, t(key)), el("strong", { id }));
    main.append(el("section", { className: "progress", id: "progressbox", ariaLabel: t("move.progress") },
      el("div", { className: "moveline" }, el("strong", { className: "pct", id: "prog-pct" }), el("span", { className: "quiet", id: "prog-count" }), el("span", { className: "quiet left", id: "prog-eta" })),
      el("div", { className: "track", id: "prog-bar", role: "progressbar", ariaLabel: t("move.progress"), "aria-valuemin": 0, "aria-valuemax": 100 }, el("div", { className: "fill" })),
      el("div", { className: "figures" }, stat("move.speed", "prog-speed"), stat("move.failed", "prog-failed"), stat("move.needsYou", "prog-waiting"), stat("move.now", "prog-current")),
      el("p", { className: "quiet small", id: "prog-wait", role: "status" })));
    S.progress = p;
    paintProgress();
    if (lastNotes.length && !S.running) main.append(el("details", { className: "stay" }, el("summary", {}, plural("move.notes", lastNotes.length, { n: lastNotes.length })), el("ul", {}, ...lastNotes.map(x => el("li", { className: "small" }, x)))));

    const filters = el("div", { className: "filtergroup", role: "group", ariaLabel: t("move.filter") }, ...["all", "waiting", "failed", "done"].map(v =>
      el("button", { type: "button", ariaPressed: String(filter === v), onclick: () => { filter = v; offset = 0; go("move", { focus: false }); } }, t(`move.filter.${v}`))));
    const search = el("input", { type: "search", placeholder: t("move.search"), value: query, ariaLabel: t("move.search") });
    search.onchange = () => { query = search.value.trim(); offset = 0; loadLedger(); };
    main.append(el("div", { className: "sectionhead" }, el("h2", {}, t("move.items")), el("div", { className: "row" }, filters, search)));
    if (filter === "waiting") return needsYou(main);
    main.append(el("div", { id: "ledger", className: "plain" }, el("p", { className: "empty quiet" }, t("move.loading"))));
    loadLedger();
  },
};
