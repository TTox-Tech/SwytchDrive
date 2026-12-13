// 2. Accounts: A (source) and B (destination), the identity Google returned, and space.
import { el, button, chip, call, quiet, busy, head, meter, notice } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";

const SIDES = { source: ["A / SOURCE", "Connect the account you're moving from."], dest: ["B / DESTINATION", "Connect a different account for the destination."] };
let cancelled = {};

function panel(side, rerender) {
  const a = S.accounts[side];
  const [label, emptyText] = SIDES[side];
  const email = el("input", { type: "email", autocomplete: "email", placeholder: side === "source" ? "you@gmail.com" : "other@gmail.com", value: a?.email ?? "", ariaLabel: `${label} email`, disabled: !!a });
  const out = el("div", { role: "status", className: "small" });
  const body = [el("span", { className: "label" }, label)];
  if (a) {
    const used = a.limit ? `${a.used} used / ${a.limit}` : `${a.used} used`;
    body.push(el("div", { className: "who" }, a.email), chip("ok", "Connected / Personal Google"),
      meter(`${label} storage`, a.used_bytes, a.limit_bytes, used), el("div", { className: "row" }, el("span", { className: "mono" }, used), el("span", { className: "mono quiet" }, a.free ? `${a.free} free` : "No storage limit")),
      button("Change account", async ev => busy(ev.currentTarget, async () => {
        await call("disconnect", { account: side });
        S.accounts[side] = null;
        S.plan = null;
        rerender();
      })));
  } else {
    const connect = button(`Connect ${side === "source" ? "A" : "B"} in browser`, async ev => busy(ev.currentTarget, async () => {
      const typed = email.value.trim();
      if (!/^[^@\s]+@[^@\s]+$/.test(typed)) { out.textContent = "Type the account's email first."; email.setAttribute("aria-invalid", "true"); return email.focus(); }
      const other = S.accounts[side === "source" ? "dest" : "source"];
      if (other && other.email.toLowerCase() === typed.toLowerCase()) { out.textContent = "These are the same Google account. Choose a different destination."; return; }
      email.removeAttribute("aria-invalid");
      const link = await call("connect", { account: side });
      cancelled[side] = false;
      const stop = button("Cancel sign-in", () => (cancelled[side] = true), { flat: true });
      out.replaceChildren(el("p", {}, "Waiting for Google sign-in in your browser…"), el("p", { className: "quiet" }, "If no browser opened, copy this link into one:"), el("input", { value: link, readOnly: true, onfocus: e => e.target.select(), ariaLabel: "Sign-in link" }), stop);
      const until = Date.now() + 10 * 60 * 1000;
      while (Date.now() < until && !cancelled[side]) {
        await new Promise(r => setTimeout(r, 3000));
        try {
          S.accounts[side] = await quiet("confirm", { account: side, email: typed });
          return rerender();
        } catch (e) {
          // The core names both addresses when Google returns another identity.
          if (String(e).includes("you typed")) { out.replaceChildren(el("p", { className: "bad" }, String(e)), el("p", {}, "Try again with the right account.")); return; }
        }
      }
      out.textContent = cancelled[side] ? "Sign-in cancelled." : "Sign-in timed out. Try again.";
    }), { primary: !S.accounts.source || side === "dest" });
    body.push(el("p", { className: "quiet" }, emptyText), email, connect);
  }
  body.push(out);
  return el("section", { className: "panel", ariaLabel: label }, ...body);
}

export default {
  hint: "Connecting only signs in. Scanning won't change either account.",
  async render(main) {
    const rerender = () => go("accounts", { focus: false });
    if (!S.accounts.source && !S.accounts.dest) {
      try { const got = await quiet("accounts"); S.accounts = { source: got.source, dest: got.dest }; } catch { /* not connected yet */ }
    }
    const { source: a, dest: b } = S.accounts;
    const ready = a && b && a.email.toLowerCase() !== b.email.toLowerCase();
    const scan = button("Scan account A", () => go("inventory", { rescan: !S.scan }), { primary: !!ready, disabled: !a });
    main.append(head("Accounts", ready ? chip("ok", "Both connected") : chip("pending", "Setup needed"), [el("b", {}, "A"), "source", el("span", {}, "→"), el("b", {}, "B"), "destination"], scan));
    main.append(el("div", { className: "accounts" }, panel("source", rerender), panel("dest", rerender)));

    const capacity = el("div", { className: "box" }, el("div", { className: "boxhead" }, el("h2", {}, "Capacity check"),
      button("Refresh", async ev => busy(ev.currentTarget, async () => { const got = await call("accounts"); S.accounts = { source: got.source, dest: got.dest }; rerender(); }))));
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
