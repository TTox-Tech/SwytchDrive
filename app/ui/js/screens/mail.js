// Gmail: an optional part of a Google source, not a migration of its own. Connect both mailboxes,
// list A (read-only), import into B with labels and dates, verify.
// Mail in A is never changed. Swytchcode rules block send, delete and edits on either side.
import { signInLink, connectionProblem, $, el, button, chip, call, quiet, busy, head, notice, table, listen, metrics, dialog, n, say } from "../ui.js";
import { S } from "../state.js";
import { go, currentScreen } from "../app.js";

const SIDES = { source: "A / SOURCE", dest: "B / DESTINATION" };
let boxes = null, view = null, running = false, failure = null, cancelled = {};

listen("mail-progress", ({ payload }) => {
  if (view) view.progress = payload;
  if (currentScreen() === "mail") paint();
});
listen("mail-finished", ({ payload }) => {
  running = false;
  view = payload;
  const p = payload.progress;
  say(p.done + p.failed === p.total ? "Mail import finished. Verify it." : "Mail import paused. The checkpoint is saved.");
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
  const pct = p.total ? (p.done / p.total) * 100 : 0;
  $("#mail-count").textContent = `${n(p.done)} / ${n(p.total)} messages`;
  $("#mail-pct").textContent = `${pct.toFixed(1)}%`;
  bar.setAttribute("aria-valuenow", Math.round(pct));
  bar.setAttribute("aria-valuetext", `${n(p.done)} of ${n(p.total)} messages`);
  bar.firstChild.style.width = `${pct}%`;
  $("#mail-failed").textContent = n(p.failed);
  $("#mail-verified").textContent = n(p.verified);
}

function panel(side) {
  const m = boxes?.[side];
  const out = el("div", { role: "status", className: "small" });
  const body = [el("span", { className: "label" }, SIDES[side])];
  if (m) {
    body.push(el("div", { className: "who" }, m.email), chip("ok", "Gmail connected"), el("span", { className: "mono quiet" }, `${n(m.total)} messages`));
  } else {
    // Usually the same Google accounts as Drive, so start from those. Sign-in still checks identity.
    const email = el("input", { type: "email", autocomplete: "email", value: S.accounts[side]?.email ?? "", placeholder: side === "source" ? "you@gmail.com" : "other@gmail.com", ariaLabel: `${SIDES[side]} email` });
    const connect = button(`Connect Gmail ${side === "source" ? "A" : "B"}`, async ev => busy(ev.currentTarget, async () => {
      const typed = email.value.trim();
      if (!/^[^@\s]+@[^@\s]+$/.test(typed)) { out.textContent = "Type the account's email first."; email.setAttribute("aria-invalid", "true"); return email.focus(); }
      email.removeAttribute("aria-invalid");
      let link;
      try { link = await quiet("mail_connect", { account: side }); }
      catch (e) { out.textContent = connectionProblem(e); return; }
      if (!out.isConnected) return;
      cancelled[side] = false;
      out.replaceChildren(link ? signInLink(link) : el("p", {}, "Sent to your browser. Do not reload the sign-in link."), button("Cancel sign-in", () => (cancelled[side] = true), { flat: true }));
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
      out.textContent = cancelled[side] ? "Sign-in cancelled." : "Sign-in timed out. Try again.";
    }), { primary: side === "source" || !!boxes?.source });
    body.push(el("p", { className: "quiet" }, "Gmail signs in separately from Drive, so Google asks for mail access once."), email, connect);
  }
  body.push(out);
  return el("section", { className: "panel", ariaLabel: `${SIDES[side]} mailbox` }, ...body);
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
  const p = view.progress;
  const left = p.total - p.done;
  const d = dialog({
    title: "Import mail into B?",
    body: [
      el("p", {}, `${n(left)} messages from ${view.source} will be added to ${view.dest}, with their labels and original dates.`),
      el("p", { className: "quiet" }, "The import reads A and adds messages to B. Check your effective Swytchcode policies first. Imported mail can't be taken back by SwytchDrive; you'd remove it in Gmail."),
    ],
    actions: [button("Cancel", () => d.close()), button("Import", async () => { d.close(); await start(btn); }, { primary: true })],
  });
}

/** The Gmail row shown under a Google source. Returns null for any other source. */
export function gmailAddon() {
  if (!S.accounts.source) return null;
  return el("div", { className: "box" },
    el("div", { className: "boxhead" }, el("h2", {}, "Also in this Google account"), button("Open Gmail", () => go("mail"))),
    el("div", { className: "boxfoot" }, el("p", { className: "quiet" }, "Gmail is optional. It signs in separately, imports into B with labels and dates, and never changes mail in A.")));
}

export default {
  hint: "Read-only on A. B only receives imports; nothing is sent, deleted or changed.",
  async render(main) {
    const back = button("Back to Scan", () => go("inventory"), { flat: true });
    if (!S.accounts.source) {
      main.append(head("Gmail", chip("quiet", "Google source only"), null, back),
        notice("Gmail is part of a Google source. Connect a Google account as A first.", "", button("Open Connect", () => go("accounts"))));
      return;
    }
    if (!boxes) boxes = await quiet("mail_accounts").catch(() => ({ source: null, dest: null }));
    if (!running) {
      const saved = await quiet("mail_status").catch(() => null);
      if (!main.isConnected || running) return;
      view = saved;
    }
    const both = boxes.source && boxes.dest;
    const p = view?.progress;
    const complete = p && p.total && p.done + p.failed === p.total;
    const state = running ? chip("info", "In progress") : !view ? chip("quiet", "Not planned") : complete && p.failed ? chip("bad", "Finished with failures") : complete ? chip("ok", "Complete") : p.done ? chip("pending", "Paused") : chip("pending", "Planned");

    const actions = [];
    if (running) actions.push(button("Pause import", async ev => busy(ev.currentTarget, async () => { await call("stop_move"); say("Pausing after the current message…"); }), { primary: true }));
    else if (view && !complete && p.total) actions.push(button(p.done ? "Resume import" : "Start import", ev => confirmStart(ev.currentTarget), { primary: true }));
    else if (complete) actions.push(button("Verify in B", async ev => busy(ev.currentTarget, async () => { view = await call("mail_verify"); go("mail", { focus: false }); }), { primary: true }));
    main.append(head("Gmail", state, view ? [el("b", {}, "A"), view.source, "→", el("b", {}, "B"), view.dest] : ["Optional part of the Google source"], back, ...actions));

    main.append(el("div", { className: "accounts" }, panel("source"), panel("dest")));

    const query = el("input", { id: "mail-query", type: "search", spellcheck: false, value: view?.query ?? "", placeholder: "All mail. Or Gmail search, e.g. after:2020/01/01 -in:spam", ariaDescribedby: "mail-query-hint" });
    const plan = button(view ? "Plan again" : "List messages in A", async ev => busy(ev.currentTarget, async () => {
      failure = null;
      view = await call("mail_plan", { query: query.value.trim() });
      go("mail", { focus: false });
    }), { primary: !view, disabled: !both || running });
    main.append(el("div", { className: "box" },
      el("div", { className: "boxhead" }, el("h2", {}, "What to move")),
      el("div", { className: "field" }, el("label", { for: "mail-query" }, el("span", { className: "label" }, "Gmail search")),
        el("div", { className: "inline" }, query, plan),
        el("small", { id: "mail-query-hint" }, both ? "Listing reads A only. Spam and Trash are left out." : "Connect both mailboxes first."))));

    if (view) {
      main.append(metrics([["Messages", n(p.total)], ["Imported", n(p.done)], ["Verified in B", n(p.verified)], ["Failed", n(p.failed)]]));
      main.append(el("div", { className: "progressbox" },
        el("div", { className: "row" }, el("span", { className: "big grow", id: "mail-count", style: "text-align:left" }), el("span", { className: "big", id: "mail-pct" })),
        el("div", { className: "track", id: "mail-bar", role: "progressbar", ariaLabel: "Messages imported", "aria-valuemin": 0, "aria-valuemax": 100 }, el("div", { className: "fill" })),
        el("div", { className: "stats small" },
          el("span", {}, "Failed ", el("b", { className: "mono", id: "mail-failed" })),
          el("span", {}, "Verified ", el("b", { className: "mono", id: "mail-verified" })))));
      paint();
    }
    if (failure) main.append(notice(failure, "error", button("Retry", ev => start(ev.currentTarget))));
    if (complete && !running) main.append(notice(p.verified === p.done ? "Every imported message was found in B." : "Import finished. Verify checks each message is in B by its Message-ID.", p.verified === p.done && p.done ? "" : "warn"));
    if (view?.notes?.length) main.append(el("div", { className: "box" }, el("div", { className: "boxhead" }, el("h2", {}, "Messages that need a look")),
      table(["Gmail id", "Why"], view.notes.map(([id, why]) => [{ name: id }, { note: why }]), "Failed messages")));
  },
};
