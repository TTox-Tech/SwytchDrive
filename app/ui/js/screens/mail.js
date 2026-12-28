// Gmail: an optional part of a Google source, not a migration of its own. Connect both mailboxes,
// list A (read-only), import into B with labels and dates, verify.
// Mail in A is never changed. Swytchcode rules block send, delete and edits on either side.
import { signInLink, connectionProblem, $, el, button, chip, call, quiet, busy, head, notice, table, listen, dialog, n, say } from "../ui.js";
import { S } from "../state.js";
import { go, currentScreen } from "../app.js";
import { alertBox } from "./plan.js";
import { problem } from "../problem.js";
import { t, plural } from "../strings.js";

let boxes = null, view = null, running = false, failure = null, cancelled = {};

listen("mail-progress", ({ payload }) => {
  if (view) view.progress = payload;
  if (currentScreen() === "mail") paint();
});
listen("mail-finished", ({ payload }) => {
  running = false;
  view = payload;
  const p = payload.progress;
  say(p.done + p.failed + (p.skipped ?? 0) === p.total ? t("mail.sayDone") : t("mail.sayPaused"));
  if (currentScreen() === "mail") go("mail", { focus: false });
});
listen("mail-failed", ({ payload }) => {
  running = false;
  failure = String(payload);
  if (currentScreen() === "mail") go("mail", { focus: false });
});

function paint() {
  const p = view?.progress, bar = $("#mail-bar");
  if (!p || !bar) return;
  const pct = p.total ? (p.done / p.total) * 100 : 0, line = t("mail.progressLine", { done: n(p.done), total: n(p.total) });
  $("#mail-pct").textContent = `${Math.floor(pct)}%`;
  $("#mail-count").textContent = line;
  bar.setAttribute("aria-valuenow", Math.round(pct));
  bar.setAttribute("aria-valuetext", line);
  bar.firstChild.style.width = `${pct}%`;
  $("#mail-done").textContent = n(p.done);
  $("#mail-failed").textContent = n(p.failed);
  $("#mail-verified").textContent = n(p.verified);
}

function panel(side) {
  const m = boxes?.[side], label = t(side === "source" ? "connect.from" : "connect.to");
  const box = el("section", { className: "box", ariaLabel: label }, el("div", { className: "sidehead" }, el("h2", {}, label)));
  if (m) {
    box.append(el("dl", {}, ...[["mail.mailbox", m.email], ["connect.status", chip("ok", t("connect.connected"))], ["mail.messages", n(m.total)]].map(([k, v]) => el("div", {}, el("dt", {}, t(k)), el("dd", {}, v)))));
    return box;
  }
  const out = el("div", { role: "status", className: "small" });
  // Usually the same Google accounts as Drive, so start from those. Sign-in still checks identity.
  const email = el("input", { type: "email", autocomplete: "email", value: S.accounts[side]?.email ?? "", placeholder: "you@gmail.com" });
  const connect = button(t("mail.connect"), ev => busy(ev.currentTarget, async () => {
    const typed = email.value.trim();
    if (!/^[^@\s]+@[^@\s]+$/.test(typed)) { out.textContent = t("mail.typeEmail"); email.setAttribute("aria-invalid", "true"); return email.focus(); }
    email.removeAttribute("aria-invalid");
    let link;
    try { link = await quiet("mail_connect", { account: side }); }
    catch (e) { out.textContent = connectionProblem(e); return; }
    if (!out.isConnected) return;
    cancelled[side] = false;
    out.replaceChildren(link ? signInLink(link) : el("p", {}, t("mail.sent")), button(t("mail.cancelSignIn"), () => (cancelled[side] = true), { flat: true }));
    const until = Date.now() + 10 * 60 * 1000;
    while (Date.now() < until && !cancelled[side]) {
      await new Promise(r => setTimeout(r, 3000));
      try {
        if (!out.isConnected || cancelled[side]) break;
        await quiet("mail_confirm", { account: side, email: typed });
        if (!out.isConnected || cancelled[side]) break;
        boxes = null;
        return go("mail", { focus: false });
      } catch (e) {
        const problem = connectionProblem(e, true);
        if (problem) { out.textContent = problem; return; }
      }
    }
    out.textContent = t(cancelled[side] ? "mail.cancelled" : "mail.timeout");
  }), { primary: side === "source" || !!boxes?.source });
  box.firstChild.append(el("label", { className: "field" }, el("span", {}, t(side === "source" ? "mail.emailFrom" : "mail.emailTo")), email), connect, el("small", {}, t("mail.separate")), out);
  return box;
}

async function start(btn) {
  await busy(btn, async () => {
    failure = null;
    await call("mail_start", { plan: view.id });
    running = true;
    go("mail", { focus: false });
  });
}

function confirmStart(btn) {
  const left = view.progress.total - view.progress.done;
  const d = dialog({ title: t("mail.confirmTitle"), body: [
    el("p", {}, plural("mail.confirmText", left, { n: n(left), from: view.source, to: view.dest })), el("p", { className: "quiet" }, t("mail.confirmNote"))],
    actions: [button(t("connect.cancel"), () => d.close()), button(t("mail.import"), async () => { d.close(); await start(btn); }, { primary: true })] });
}

// Sent, but the answer was lost and Gmail can't be asked: only the person can tell.
function unsure() {
  const list = view.unsure, answer = (id, found) => ev => busy(ev.currentTarget, async () => { view = await call("mail_settle", { ids: [id], found }); go("mail", { focus: false }); });
  const row = ([id, search]) => el("div", { className: "boxfoot" },
    el("div", { className: "grow" }, search ? el("span", {}, t("mail.searchFor"), " ", el("code", {}, `rfc822msgid:${search}`)) : el("span", { className: "quiet" }, t("mail.noId"))),
    el("div", { className: "actions" }, button(t("mail.there"), answer(id, "there")), button(t("mail.missing"), answer(id, "missing")), button(t("mail.skip"), answer(id, "skip"), { flat: true })));
  return el("section", { className: "box asks", ariaLabel: t("mail.look") }, el("div", { className: "boxhead" }, el("div", {}, el("h2", {}, plural("mail.unsure", list.length, { n: n(list.length) })), el("small", {}, t("mail.unsureText", { to: view.dest })))), ...list.map(row));
}

export default {
  async render(main) {
    const back = button(t("mail.back"), () => go("connect"), { flat: true });
    if (!S.accounts.source) {
      main.append(head(t("mail.title")), notice(t("mail.needGoogle"), "", button(t("scan.openConnect"), () => go("connect"))));
      return;
    }
    if (!boxes) boxes = await quiet("mail_accounts").catch(() => ({ source: null, dest: null }));
    if (!running) {
      const saved = await quiet("mail_status").catch(() => null);
      if (!main.isConnected || running) return;
      view = saved;
    }
    const both = boxes.source && boxes.dest, p = view?.progress;
    const settled = p ? p.done + p.failed + (p.skipped ?? 0) : 0, complete = p && p.total && settled === p.total;
    // Nothing left to import until the person has answered.
    const asking = !running && view?.unsure?.length > 0, waits = asking && settled + view.unsure.length === p.total;
    let act = null;
    if (running) act = button(t("mail.pause"), ev => busy(ev.currentTarget, async () => { await call("stop_move"); say(t("mail.pausing")); }));
    else if (complete) act = button(t("mail.verify"), ev => busy(ev.currentTarget, async () => { view = await call("mail_verify"); go("mail", { focus: false }); }), { primary: true });
    else if (p?.total && !waits) act = button(t(p.done ? "mail.resume" : "mail.import"), ev => confirmStart(ev.currentTarget), { primary: true });
    main.append(head(t("mail.title"), null, null, back, act), el("p", { className: "quiet lead" }, t("mail.text")));
    if (failure) main.append(alertBox("bad", t("mail.stopped"), problem(failure), button(t("move.tryAgain"), ev => start(ev.currentTarget))));
    if (asking) main.append(unsure());
    if (view && (running || p.done || complete)) {
      const stat = (key, id) => el("div", {}, el("span", { className: "label" }, t(key)), el("strong", { id }));
      main.append(el("section", { className: "progress", ariaLabel: t("mail.progress") },
        el("div", { className: "moveline" }, el("strong", { className: "pct", id: "mail-pct" }), el("span", { className: "quiet", id: "mail-count" })),
        el("div", { className: "track", id: "mail-bar", role: "progressbar", ariaLabel: t("mail.progress"), "aria-valuemin": 0, "aria-valuemax": 100 }, el("div", { className: "fill" })),
        el("div", { className: "figures" }, stat("mail.imported", "mail-done"), stat("move.failed", "mail-failed"), stat("mail.verified", "mail-verified"))));
      paint();
      if (complete && !running) main.append(el("p", { className: "quiet lead" }, t(p.done && p.verified === p.done ? "mail.allFound" : "mail.finished")));
    }
    main.append(el("div", { className: "accounts" }, panel("source"), panel("dest")));
    const query = el("input", { id: "mail-query", type: "search", spellcheck: false, value: view?.query ?? "", placeholder: t("mail.example"), ariaLabel: t("mail.search"), ariaDescribedby: "mail-query-hint" });
    const count = button(t("mail.count"), ev => busy(ev.currentTarget, async () => {
      failure = null;
      view = await call("mail_plan", { query: query.value.trim() });
      go("mail", { focus: false });
    }), { primary: both && !view, disabled: !both || running });
    main.append(el("section", { className: "which" }, el("h2", {}, t("mail.which")), el("div", { className: "inline" }, query, count), el("small", { id: "mail-query-hint" }, t(both ? "mail.searchHint" : "mail.connectBoth")),
      p?.total && !p.done ? el("p", {}, t("mail.progressLine", { done: 0, total: n(p.total) })) : null));
    if (view?.notes?.length) main.append(el("div", { className: "sectionhead" }, el("h2", {}, t("mail.look"))), el("div", { className: "plain" }, table([t("mail.id"), t("move.what")], view.notes.map(([id, why]) => [{ name: id }, { note: why }]), t("mail.look"))));
  },
};
