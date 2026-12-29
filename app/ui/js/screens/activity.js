// Activity: the saved move, every Swytchcode call with its decision, and the result of each file.
import { el, button, chip, quiet, busy, head, notice, table, dialog, confirm, say, when, n } from "../ui.js";
import { go } from "../app.js";
import { S } from "../state.js";
import { nameFrom } from "../movedraft.js";
import { itemDetail, jobName, splitPath, statusChip } from "./move.js";
import { alertBox } from "./plan.js";
import { reason, withCode } from "../problem.js";
import { t } from "../strings.js";

const PAGE = 50;
const clock = iso => new Date(iso).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false });
const link = (label, onclick, title) => el("button", { type: "button", className: "link rowname", title, onclick }, label);
const job = (filter, query, offset, limit, past = null) => quiet("job_view", { filter, query, offset, limit, past }).catch(() => null);
const facts = rows => el("dl", { className: "compact" }, ...rows.filter(Boolean).map(([key, v]) => el("div", {}, el("dt", {}, t(key)), el("dd", {}, v))));

/** "1 to 50 of 4,906" with Previous and Next. Nothing when it all fits on one page. */
function pager(at, matched, move) {
  if (matched <= PAGE) return "";
  return el("div", { className: "underline" }, el("small", {}, t("move.page", { a: n(at + 1), b: n(Math.min(at + PAGE, matched)), n: n(matched) })),
    el("div", { className: "actions" }, button(t("move.prev"), () => move(Math.max(0, at - PAGE)), { disabled: at === 0 }), button(t("move.next"), () => move(at + PAGE), { disabled: at + PAGE >= matched })));
}
const pick = (label, value, options, change) => el("select", { ariaLabel: t(label), onchange: e => change(e.target.value) }, ...options.map(([id, key]) => el("option", { value: id, selected: id === value }, t(key))));
const finder = (label, value, change) => el("input", { type: "search", placeholder: t(label), ariaLabel: t(label), value, onchange: e => change(e.target.value.trim()) });

const saved = r => say(t("export.saved", { path: r.path }));
function exportLog(what) {
  const kind = pick("export.what", what, [["calls", "nav.calls"], ["files", "nav.files"]], v => { format.querySelector("[value=jsonl]").disabled = v === "files"; if (v === "files") format.value = "csv"; });
  const format = pick("export.format", "csv", [["csv", "export.csv"], ["jsonl", "export.jsonl"]], () => {});
  format.querySelector("[value=jsonl]").disabled = what === "files";
  confirm({ title: t("export.title"), text: [el("label", { className: "field" }, el("span", {}, t("export.what")), kind), el("label", { className: "field" }, el("span", {}, t("export.format")), format)],
    note: t("export.note"), yes: t("export.yes"), run: async () => {
      try { saved(await (kind.value === "files" ? quiet("export_audit", { filter: "all" }) : quiet("export_calls", { format: format.value }))); } catch { throw t("export.failed"); }
    } });
}

/** "Today", "Yesterday" or the date, in this computer's own time. */
function day(iso) {
  const at = new Date(iso), back = new Date();
  if (at.toDateString() === back.toDateString()) return t("history.today");
  back.setDate(back.getDate() - 1);
  return at.toDateString() === back.toDateString() ? t("history.yesterday") : at.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long", year: "numeric" });
}
/** Rows under a heading per day. Records from before accounts were noted say so in theirs. */
function byDay(headers, list, caption) {
  const days = new Map();
  for (const { at, recorded, row } of list) {
    const key = recorded ? day(at) : t("history.unrecorded", { day: day(at) });
    days.set(key, [...(days.get(key) ?? []), row]);
  }
  return [...days].map(([key, rows]) => el("section", { ariaLabel: key }, el("h2", { className: "day" }, key), el("div", { className: "plain" }, table(headers, rows, `${caption}, ${key}`))));
}
/** Whose records these are. A key does not say which account it belongs to. */
const whose = () => el("p", { className: "quiet small" }, S.doctor?.token || S.doctor?.environment || !S.doctor?.session ? t("history.key") : t("history.of", { who: S.doctor.session }));

export const moves = {
  async render(main) {
    const [v, past, mail] = await Promise.all([job("all", "", 0, 1), quiet("past_moves").catch(() => null), quiet("mail_line").catch(() => null)]);
    if (!main.isConnected) return;
    const p = v?.progress, begun = v && (v.resumable || p.done || p.failed || p.waiting);
    main.append(head(t("nav.moves")));
    if (!past) main.append(notice(t("moves.failed"), "error", button(t("connect.retry"), () => go("moves"))));
    if (!begun && !mail && !past?.length) {
      if (past) main.append(el("div", { className: "blank" }, el("h2", {}, t("moves.none")), el("p", { className: "quiet" }, t("moves.noneText")), el("div", {}, button(t("moves.start"), () => go("connect"), { primary: true }))));
      return;
    }
    const line = (m, name, open, resume) => {
      const q = m.progress, over = q.done === q.total;
      const result = q.failed ? chip("bad", t("verify.nFailed", { n: n(q.failed) })) : q.waiting ? chip("pending", t("verify.nWaiting", { n: n(q.waiting) })) : over ? chip("ok", t("move.done")) : chip("quiet", t("moves.partly", { done: n(q.done), total: n(q.total) }));
      return { at: m.at, recorded: m.recorded, row: [open ? link(name, open) : name, { note: m.source ?? "" }, { note: m.dest ?? "" }, { num: n(q.total) }, result, resume ?? ""] };
    };
    const mailName = m => m.names[0] ? t("moves.mailWith", { query: m.names[0] }) : t("moves.mail");
    const now = begun ? [line(v, jobName(v), () => go(p.done === p.total ? "verify" : "move"))] : [];
    if (mail) now.push(line(mail, mailName(mail), () => go("mail")));
    const earlier = (past ?? []).map(m => {
      const out = el("small", { role: "status", className: "bad" });
      return line(m, m.mail ? mailName(m) : nameFrom(m.names, m.dest), m.mail ? null : () => go("files", { past: m }), m.resumable ? el("span", {}, button(t("fresh.resume"), ev => busy(ev.currentTarget, async () => {
        try { await quiet("resume_past", { id: m.id }); } catch (e) { out.textContent = withCode(t(reason(e).includes("is busy") ? "moves.busy" : "moves.notResumed"), e); return; }
        if (m.mail) return go("mail");
        S.job = await job("all", "", 0, 1);
        go("move");
      }), { disabled: S.running }), out) : "");
    });
    main.append(whose(), ...byDay([t("nav.move"), t("connect.from"), t("connect.to"), `#${t("move.items")}`, t("verify.result"), t("moves.next")], [...now, ...earlier], t("nav.moves")));
  },
};

const DECISION = { ALLOW: "ok", BLOCK: "bad", "REQUIRES APPROVAL": "pending", UNAVAILABLE: "quiet" };
const decision = d => chip(DECISION[d] ?? "quiet", ({ ALLOW: t("policy.allowed"), BLOCK: t("policy.blocked"), "REQUIRES APPROVAL": t("policy.needsYou"), UNAVAILABLE: t("calls.unavailable") })[d] ?? d);
// Swytchcode's own method name, in words when the app knows it.
const CALLS = new Set(["drive.about.list", "drive.file.get", "drive.file.list", "drive.file.create", "drive.file.update", "drive.file.copy.create", "drive.file.permissions.create", "drive.file.permissions.update", "drive.file.permissions.get",
  "drive.file.permissions.delete", "gmail.users.getProfile", "gmail.users.messages.get", "gmail.users.messages.list", "gmail.users.messages.import", "gmail.users.labels.list", "gmail.users.labels.create"]);
const action = tool => CALLS.has(tool) ? t(`call.${tool}`) : el("code", {}, tool);
const account = actor => ({ A: t("connect.from"), B: t("connect.to") })[actor] ?? actor;

function callDetail(r) {
  const d = dialog({ title: t("calls.one"), body: facts([["calls.time", when(r.at)], ["connect.account", account(r.actor)], ["policy.action", action(r.tool)], ["calls.method", el("code", {}, r.tool)],
    r.target ? ["calls.target", el("code", {}, r.target)] : null, ["rules.decision", decision(r.decision)], ["verify.result", r.code ? t("calls.withCode", { result: r.result, code: r.code }) : r.result], ["calls.took", t("calls.ms", { n: n(r.ms) })]]),
  actions: [button(t("scan.close"), () => d.close())] });
}

let dec = "all", find = "", at = 0;
export const calls = {
  async render(main) {
    const again = () => go("calls", { focus: false }), set = change => { change(); at = 0; again(); };
    const v = await quiet("calls", { decision: dec, query: find, offset: at, limit: PAGE }).catch(() => null);
    if (!main.isConnected) return;
    const state = el("span", { role: "status", id: "log-state" }), broken = el("div", { role: "status" });
    // Every line carries the hash of the one before it, so a removed or edited line shows (F-107).
    const check = async () => {
      state.replaceChildren(chip("quiet", t("calls.checking")));
      broken.replaceChildren();
      const i = await quiet("audit_integrity").catch(() => null);
      if (!state.isConnected) return;
      if (!i) return state.replaceChildren(chip("pending", t("calls.unread")));
      if (!i.breaks.length && !i.cut) {
        state.title = [i.before_chain ? t("calls.older", { n: n(i.before_chain) }) : "", i.unreadable ? t("calls.torn", { n: n(i.unreadable) }) : ""].filter(Boolean).join(" ");
        return state.replaceChildren(chip("ok", t("calls.intact", { n: n(i.lines) })));
      }
      const first = (i.before_chain || 0) + 1;
      if (!i.breaks.length) {
        state.replaceChildren(chip("bad", t("calls.broken")));
        broken.replaceChildren(alertBox("bad", t("calls.cut"), t("calls.cutText")),
          facts([["calls.proven", i.lines >= first ? t("calls.lines", { a: n(first), b: n(i.lines) }) : t("calls.noLines")], ["calls.todo", t("calls.todoText")], ["nav.moves", t("calls.movesText")]]));
        return;
      }
      const bad = i.breaks[0];
      state.replaceChildren(chip("bad", t("calls.broken")));
      broken.replaceChildren(alertBox("bad", t("calls.brokenAt", { n: n(bad) }), t("calls.brokenText")),
        facts([["calls.proven", bad > first ? t("calls.lines", { a: n(first), b: n(bad - 1) }) : t("calls.noLines")], ["calls.doubt", t("calls.lines", { a: n(bad), b: n(i.lines) })], ["calls.todo", t("calls.todoText")], ["nav.moves", t("calls.movesText")]]));
    };
    main.append(head(t("nav.calls"), null, null, button(t("calls.check"), ev => busy(ev.currentTarget, check), { disabled: !v?.total }), button(t("export.yes"), () => exportLog("calls"), { disabled: !v?.total })), broken);
    if (!v) { main.append(notice(t("calls.failed"), "error", button(t("connect.retry"), again))); return; }
    if (!v.total) { main.append(el("div", { className: "blank" }, el("h2", {}, t("calls.none")), el("p", { className: "quiet" }, t("calls.noneText")))); return; }
    const rows = v.rows.map(r => ({ at: r.at, recorded: !!r.account, row: [link(clock(r.at), () => callDetail(r)), { note: account(r.actor) }, action(r.tool), r.target ? el("code", { title: r.target }, r.target.length > 16 ? `${r.target.slice(0, 6)}…${r.target.slice(-4)}` : r.target) : "", decision(r.decision), { note: r.result }] }));
    main.append(el("div", { className: "toolbar" }, pick("rules.decision", dec, [["all", "calls.all"], ["ALLOW", "policy.allowed"], ["BLOCK", "policy.blocked"], ["REQUIRES APPROVAL", "policy.needsYou"], ["UNAVAILABLE", "calls.unavailable"]], x => set(() => { dec = x; })),
      finder("calls.search", find, x => set(() => { find = x; })), el("span", { className: "grow" }), state),
    whose(), v.others ? el("p", { className: "quiet small" }, t("history.others", { n: n(v.others) })) : "",
    ...rows.length ? byDay([t("calls.time"), t("connect.account"), t("policy.action"), t("calls.target"), t("rules.decision"), t("verify.result")], rows, t("nav.calls"))
      : [el("p", { className: "quiet" }, t("scan.noMatch"), " ", button(t("scan.clearFilters"), () => set(() => { dec = "all"; find = ""; }), { flat: true }))],
    pager(at, v.matched, x => { at = x; again(); }));
    check();
  },
};

let show = "all", name = "", from = 0;
export const files = {
  // `past`: an earlier move, opened from Moves. Without it, the current move.
  async render(main, { past = null } = {}) {
    const again = () => go("files", { focus: false, past }), set = change => { change(); from = 0; again(); };
    const v = await job(show, name, from, PAGE, past?.id);
    if (!main.isConnected) return;
    main.append(head(t("nav.files"), null, null, past ? button(t("files.current"), () => go("files")) : button(t("export.yes"), () => exportLog("files"), { disabled: !v?.id })));
    if (past) main.append(el("p", { className: "quiet small" }, t("files.past", { name: nameFrom(past.names, past.dest), day: day(past.at) })));
    if (!v?.id) { main.append(el("div", { className: "blank" }, el("h2", {}, t("files.none")), el("p", { className: "quiet" }, t("files.noneText")))); return; }
    const rows = (v.rows ?? []).map(r => { const [file, folder] = splitPath(r.path); return [link(file, () => itemDetail(r), r.path), { note: folder }, statusChip(r.status)]; });
    main.append(el("div", { className: "toolbar" }, pick("verify.result", show, [["all", "files.all"], ["done", "move.filter.done"], ["failed", "status.failed"], ["waiting", "status.waiting"], ["skipped", "status.skipped"]], x => set(() => { show = x; })), finder("files.search", name, x => set(() => { name = x; }))),
      rows.length ? el("div", { className: "plain" }, table([t("files.file"), t("move.folder"), t("files.last")], rows, t("nav.files"))) : el("p", { className: "quiet" }, t("scan.noMatch")),
      pager(from, v.matched, x => { from = x; again(); }));
  },
};
