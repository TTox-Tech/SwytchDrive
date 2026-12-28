// Move and Verify for a copy between two storage accounts. The plan file keeps the place, so a
// pause, a closed window or a failed object never means starting over.
import { $, el, button, chip, call, quiet, busy, head, notice, table, listen, dialog, say, n } from "../ui.js";
import { S } from "../state.js";
import { go, currentScreen } from "../app.js";
import { askToNotify } from "../notify.js";
import { D, moveName, placeName } from "../movedraft.js";
import { splitPath, waits } from "./move.js";
import { armed, begin, byHand, disarm, onTime, H } from "../hours.js";
import { alertBox } from "./plan.js";
import { problem, problemCell } from "../problem.js";
import { t, plural } from "../strings.js";

export const size = b => b >= 1e12 ? `${(b / 1e12).toFixed(2)} TB` : b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : b >= 1e3 ? `${Math.round(b / 1e3)} KB` : `${b} B`;

let live = null, failure = null, samples = [];
/** A storage copy or its check is what runs now, not a Google move. */
export const storageRuns = () => S.running && live !== null;
export const storageStatus = () => quiet("objects_status").catch(() => null);
const open = () => ["move", "verify"].includes(currentScreen());

listen("objects-progress", ({ payload: p }) => {
  live = p;
  const now = Date.now();
  if (samples.length && samples[0].phase !== p.phase) samples = [];
  samples = [...samples.filter(s => now - s.at < 60000), { at: now, bytes: p.bytes_done ?? 0, phase: p.phase }];
  if (open()) paint();
});
const ended = () => { S.running = false; live = null; samples = []; if (open()) go(currentScreen(), { focus: false }); };
listen("objects-finished", ({ payload: s }) => {
  const checked = live?.phase === "verify";
  if (currentScreen() !== "console" && !checked) say(t(s.done === s.items ? "move.finished" : "move.pausedSaved"));
  ended();
});
listen("objects-failed", ({ payload }) => { failure = String(payload); ended(); });

async function run(cmd, args = {}) {
  failure = null;
  await call(cmd, args);
  S.running = true;
  live = { phase: cmd === "objects_verify" ? "verify" : "copy" };
}
/** Start the plan with exactly the hash the person saw. */
const start = plan => run("objects_start", { plan, limitMb: H.mb || null });
export const startStorage = async hash => { askToNotify(); await begin("storage", hash, () => start(hash)); go("move"); };
onTime("storage", async plan => { failure = null; await quiet("objects_start", { plan, limitMb: H.mb || null }); S.running = true; live = { phase: "copy" }; if (open()) go("move", { focus: false }); });

const perSecond = () => {
  const a = samples[0], b = samples.at(-1);
  return a && b.at - a.at > 3000 ? (b.bytes - a.bytes) / ((b.at - a.at) / 1000) : 0;
};

let shown = null;
function paint() {
  if (!$("#st-bar") || !shown) return;
  const verify = live?.phase === "verify", total = verify ? shown.done : shown.items, done = live?.done ?? (verify ? 0 : shown.done);
  const pct = total ? (done / total) * 100 : 0, count = t("move.count", { done: n(done), total: n(total) });
  $("#st-pct").textContent = `${Math.floor(pct)}%`;
  $("#st-count").textContent = count;
  const bar = $("#st-bar");
  bar.setAttribute("aria-valuenow", Math.round(pct));
  bar.setAttribute("aria-valuetext", count);
  bar.firstChild.style.width = `${pct}%`;
  if (verify || !$("#st-bytes")) return;
  const rate = perSecond();
  $("#st-bytes").textContent = t("storageMove.of", { done: size(live?.bytes_done ?? shown.bytes_done), total: size(shown.bytes) });
  $("#st-speed").textContent = !S.running ? "—" : rate ? t("storageMove.rate", { size: size(rate) }) : t("move.measuring");
  $("#st-failed").textContent = n(live?.failed ?? shown.failed);
  $("#st-now").textContent = live?.current ? splitPath(live.current)[0] : "—";
}
const bar = label => [
  el("div", { className: "moveline" }, el("strong", { className: "pct", id: "st-pct" }), el("span", { className: "quiet", id: "st-count" })),
  el("div", { className: "track", id: "st-bar", role: "progressbar", ariaLabel: label, "aria-valuemin": 0, "aria-valuemax": 100 }, el("div", { className: "fill" }))];
const pause = () => button(t("chat.pause"), ev => busy(ev.currentTarget, async () => { disarm(); await call("stop_move"); say(t("move.pausing")); }));
const objects = (rows, title, last) => el("div", { className: "plain" }, table([t("scan.name"), t("move.folder"), ...(last ? [t(last)] : [])],
  rows.map(([key, why]) => { const [name, folder] = splitPath(key); return [{ name }, { note: folder }, ...(last ? [{ note: problemCell(why) }] : [])]; }), t(title)));

export async function storageMove(main) {
  const s = await storageStatus();
  if (!main.isConnected) return;
  shown = s;
  if (live?.phase === "verify") return storageVerify(main);
  const held = !S.running && armed?.held && armed.kind === "storage" && armed.plan === s?.hash;
  if (!s || !(held || S.running || failure || s.done || s.failed)) {
    main.append(head(t("nav.move")), notice(t("move.none"), "", button(t("move.openPlan"), () => go("plan"))));
    return;
  }
  const all = s.done === s.items, onlyFailed = !S.running && s.failed > 0 && s.done + s.failed === s.items;
  const goOn = async () => { await start(s.hash); byHand("storage", s.hash); go("move", { focus: false }); };
  const again = label => button(label, ev => busy(ev.currentTarget, goOn), { primary: true });
  main.append(head(moveName(), null, null, S.running ? pause() : all ? button(t("move.verify"), () => go("verify"), { primary: true }) : again(onlyFailed ? plural("move.retry", s.failed, { n: n(s.failed) }) : t(held ? "hours.now" : "move.resume"))));
  if (held) main.append(waits(() => go("move", { focus: false })));
  if (failure && !S.running) main.append(alertBox("bad", t("move.stopped"), problem(failure)));
  const stat = (key, id) => el("div", {}, el("span", { className: "label" }, t(key)), el("strong", { id }));
  main.append(el("section", { className: "progress", ariaLabel: t("move.progress") }, ...bar(t("move.progress")),
    el("div", { className: "figures" }, stat("storageMove.copied", "st-bytes"), stat("move.speed", "st-speed"), stat("move.failed", "st-failed"), stat("move.now", "st-now"))));
  paint();
  if (s.failures.length) main.append(el("div", { className: "sectionhead" }, el("h2", {}, plural("storageMove.failed", s.failed, { n: n(s.failed) }))), objects(s.failures, "move.filter.failed", "move.what"));
}

export async function storageVerify(main) {
  const s = shown = await storageStatus();
  if (!main.isConnected) return;
  if (!s?.done) {
    main.append(head(t("nav.verify")), notice(t("verify.nothing"), "", button(t("plan.openMove"), () => go("move"))));
    return;
  }
  const checking = S.running && live?.phase === "verify", checked = s.verified + s.different;
  const check = button(t(checked ? "verify.again" : "verify.check"), ev => busy(ev.currentTarget, async () => { await run("objects_verify"); go("verify", { focus: false }); }), { primary: checked < s.done, disabled: S.running });
  main.append(head(moveName(), null, null, checking ? pause() : check));
  if (failure && !S.running) main.append(alertBox("bad", t("storageMove.checkStopped"), problem(failure)));
  if (checking) {
    main.append(el("section", { className: "progress", ariaLabel: t("storageMove.checking") }, ...bar(t("storageMove.checking")), el("p", { className: "quiet small" }, t("storageMove.checkingText"))));
    paint();
    return;
  }
  const to = s.dest, whole = s.verified === s.items;
  main.append(s.different ? alertBox("bad", plural("storageMove.differ", s.different, { n: n(s.different) }), t("storageMove.differText", { to }))
    : whole ? el("p", { className: "state ok result" }, el("span", { className: "dot", ariaHidden: "true" }), el("span", {}, el("strong", {}, plural("verify.all", s.verified, { n: n(s.verified), to })), el("br"), el("span", { className: "quiet" }, t("verify.unchanged"))))
      : alertBox("pending", checked ? plural("verify.some", s.items - s.verified, { n: n(s.items - s.verified), total: n(s.items) }) : t("verify.notYet"), t(s.done < s.items ? "storageMove.notAll" : "verify.notYetText")));
  if (s.differ.length) main.append(el("div", { className: "sectionhead" }, el("h2", {}, t("verify.wrong"))), objects(s.differ.map(k => [k]), "verify.wrong"));
  const fact = (k, v) => el("div", {}, el("dt", {}, t(k)), el("dd", {}, v));
  main.append(el("section", { className: "box" }, el("dl", {}, fact("connect.from", placeName(D.source)), fact("connect.to", to), fact("storageMove.copied", `${n(s.done)}, ${size(s.bytes_done)}`), fact("verify.checked", n(s.verified)), s.skipped ? fact("plan.already", n(s.skipped)) : "", fact("plan.id", el("code", {}, s.hash.slice(0, 12))))));
}

/** Ask once, with what it moves and through where. */
export function confirmStorage(p, to) {
  const yes = button(t("plan.startStorage"), ev => busy(ev.currentTarget, async () => { d.close(); await startStorage(p.hash); }), { primary: true });
  const d = dialog({ title: t("storageMove.startTitle"), body: [el("p", {}, plural("storageMove.start", p.items, { n: n(p.items), size: size(p.bytes), to })),
    el("p", { className: "quiet" }, t(p.route === "streamed" ? "storageMove.throughHere" : "plan.pathServer"))], actions: [button(t("plan.cancel"), () => d.close()), yes] });
}
