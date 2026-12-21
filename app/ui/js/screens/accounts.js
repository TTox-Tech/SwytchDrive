// 2. Accounts: A (source) and B (destination), the identity Google returned, and space.
import { openPairs } from "./pairs.js";
import { signInLink, connectionProblem, el, button, chip, call, quiet, busy, head, meter, notice } from "../ui.js";
import { S } from "../state.js";
import { go, currentScreen } from "../app.js";
import { t } from "../strings.js";

const SIDES = { source: ["A / SOURCE", "Connect the account you're moving from."], dest: ["B / DESTINATION", "Connect a different account for the destination."] };
let cancelled = {};

function panel(side, rerender) {
  const a = S.accounts[side];
  const [label, emptyText] = SIDES[side];
  // A draft survives a webview reload. Only the provider can establish identity.
  const key = "drive-email-" + side;
  let draft = "";
  try {
    if (a) sessionStorage.removeItem(key);
    else draft = sessionStorage.getItem(key) ?? "";
  } catch { /* Storage may be disabled in the webview. */ }
  const email = el("input", { type: "email", autocomplete: "email", placeholder: side === "source" ? "you@gmail.com" : "other@gmail.com", value: a?.email ?? draft, ariaLabel: `${label} email`, disabled: !!a });
  email.oninput = () => {
    try {
      if (email.value) sessionStorage.setItem(key, email.value);
      else sessionStorage.removeItem(key);
    } catch { /* Keep the form usable without storage. */ }
  };
  const out = el("div", { role: "status", className: "small" });
  const body = [el("span", { className: "label" }, label)];
  if (a) {
    const used = a.limit ? `${a.used} used / ${a.limit}` : `${a.used} used`;
    body.push(el("div", { className: "who" }, a.email), chip("ok", "Connected / Personal Google"),
      meter(`${label} storage`, a.used_bytes, a.limit_bytes, used), el("div", { className: "row" }, el("span", { className: "mono" }, used), el("span", { className: "mono quiet" }, a.free ? `${a.free} free` : "No storage limit")),
      button("Change account", async ev => busy(ev.currentTarget, async () => {
        await call("disconnect", { account: side });
        if (!ev.target.isConnected) return;
        rerender();
      })));
  } else {
    const connect = button(`Connect ${side === "source" ? "A" : "B"} in browser`, async ev => busy(ev.currentTarget, async () => {
      const typed = email.value.trim();
      if (!/^[^@\s]+@[^@\s]+$/.test(typed)) { out.textContent = "Type the account's email first."; email.setAttribute("aria-invalid", "true"); return email.focus(); }
      const other = S.accounts[side === "source" ? "dest" : "source"];
      if (other && other.email.toLowerCase() === typed.toLowerCase()) { out.textContent = "These are the same Google account. Choose a different destination."; return; }
      email.removeAttribute("aria-invalid");
      let link;
      try { link = await quiet("connect", { account: side }); }
      catch (e) { out.textContent = connectionProblem(e); return; }
      if (!out.isConnected) return;
      cancelled[side] = false;
      const stop = button("Cancel sign-in", () => (cancelled[side] = true), { flat: true });
      out.replaceChildren(link ? signInLink(link) : el("p", {}, "Sent to your browser. If the link was refused, cancel and start a fresh sign-in. Do not reload it."), stop);
      const until = Date.now() + 10 * 60 * 1000;
      while (Date.now() < until && !cancelled[side]) {
        await new Promise(r => setTimeout(r, 3000));
        try {
          if (!out.isConnected || cancelled[side]) break;
          await quiet("confirm", { account: side, email: typed });
          if (!out.isConnected || cancelled[side]) break;
          return rerender();
        } catch (e) {
          const problem = connectionProblem(e, true);
          if (problem) { out.textContent = problem; return; }
        }
      }
      out.textContent = cancelled[side] ? "Sign-in cancelled." : "Sign-in timed out. Try again.";
    }), { primary: !S.accounts.source || side === "dest" });
    if (draft) out.textContent = "Email restored. Not connected yet. Click Connect for a new sign-in link.";
    body.push(el("p", { className: "quiet" }, S.accounts[side + "_issue"] ? "Account unavailable. Connect below or check Swytchcode access and refresh." : emptyText), email, connect);
  }
  body.push(out);
  return { email, view: el("section", { className: "panel", ariaLabel: label }, ...body) };
}

export default {
  async render(main) {
    // The first step of a move, and a place of its own in the menu.
    const step = currentScreen() === "connect", title = t(step ? "nav.connect" : "place.accounts");
    const rerender = () => go(step ? "connect" : "accounts", { focus: false });
    main.replaceChildren(head(title), el("p", { role: "status" }, "Checking Google accounts…"));
    const got = await quiet("accounts").catch(() => null);
    if (!main.isConnected) return;
    main.replaceChildren();
    if (!got) {
      main.append(head(title), notice("Account check failed. Check Swytchcode login and setup.", "error"), button("Retry", rerender));
      return;
    }
    if (S.accounts.source?.email !== got.source?.email || S.accounts.dest?.email !== got.dest?.email) {
      S.scan = S.plan = null;
      S.nodes.clear();
      S.picked.clear();
      S.per = {};
    }
    S.accounts = got;
    const { source: a, dest: b } = S.accounts;
    const ready = a && b && a.email.toLowerCase() !== b.email.toLowerCase();
    const scan = button("Scan account A", () => go("inventory", { rescan: !S.scan }), { primary: !!ready, disabled: !a });
    const panels = ["source", "dest"].map(side => panel(side, rerender));
    const presets = button("Drive presets", () => openPairs(main, panels.map(p => p.email)));
    main.append(head(title, ready ? chip("ok", "Both connected") : chip("pending", !a && !b ? "Connect A and B" : !a ? "Connect A" : !b ? "Connect B" : "Choose different accounts"), [el("b", {}, "A"), "source", el("span", {}, "→"), el("b", {}, "B"), "destination"], presets, scan));
    main.append(el("div", { className: "accounts" }, ...panels.map(p => p.view)));

    const capacity = el("div", { className: "box" }, el("div", { className: "boxhead" }, el("h2", {}, "Capacity check"),
      button("Refresh", rerender)));
    if (a && b) {
      const room = b.free_bytes == null || b.free_bytes >= a.used_bytes;
      capacity.append(el("div", { className: "boxfoot" }, room
        ? el("p", {}, `Both accounts are connected. B has ${b.free ?? "no limit"} free, A uses ${a.used}. Scanning won't change either account.`)
        : el("p", {}, chip("pending", "Low space"), ` B has ${b.free} free. A uses ${a.used}. Scan A to choose a smaller scope.`)));
    } else {
      capacity.append(el("div", { className: "boxfoot" }, el("p", { className: "quiet" }, "Connect both accounts to compare storage.")));
    }
    main.append(capacity);
    if (a && b && !ready) main.append(notice("These are the same Google account. Choose a different destination.", "error"));
  },
};
