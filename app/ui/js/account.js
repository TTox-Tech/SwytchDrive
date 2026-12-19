// The Swytchcode account block, shared by Setup and Settings: who is signed in, "Not you?",
// browser sign-in, or an API key instead. Secrets never stay in the page after saving.
import { signInLink, el, button, chip, call, quiet, busy, dialog } from "./ui.js";
import { S } from "./state.js";

export function swytchcodeAccount(status) {
  const who = el("div", { className: "row" });
  const link = el("div", { className: "grow" });
  const cli = el("div", { className: "row" });
  const key = el("input", { id: "sc-key", type: "password", autocomplete: "off", spellcheck: false, ariaDescribedby: "sc-key-hint", ariaLabel: "Swytchcode API key" });
  const toggle = button("Show", () => { const hidden = key.type === "password"; key.type = hidden ? "text" : "password"; toggle.textContent = hidden ? "Hide" : "Show"; });
  toggle.setAttribute("aria-controls", "sc-key");
  const keyBox = el("details", {}, el("summary", {}, "Use an API key instead"),
    el("div", { className: "inline" }, key, toggle), el("small", { id: "sc-key-hint" }, "A workspace key from Swytchcode. Kept in the OS keychain (or the encrypted demo volume)."));

  const refresh = async () => {
    S.doctor = await quiet("doctor").catch(() => S.doctor ?? {});
    paint(S.doctor);
  };

  const signIn = button("Sign in with browser", ev => busy(ev.currentTarget, async () => {
    status.textContent = "Starting Swytchcode sign-in…";
    try {
      const pending = await quiet("swytchcode_login");
      if (!pending) { await refresh(); status.textContent = "This device is already signed in to Swytchcode."; return; }
      if (pending.manual) link.replaceChildren(signInLink(pending.manual));
      status.textContent = "Approve the sign-in in your browser.";
      const until = Date.now() + 10 * 60 * 1000;
      while (Date.now() < until) {
        await new Promise(resolve => setTimeout(resolve, 3000));
        if (!who.isConnected) return;
        if (!await quiet("swytchcode_session")) continue;
        await refresh();
        status.textContent = "Signed in to Swytchcode.";
        return;
      }
      status.textContent = "Sign-in timed out. Try again.";
    } catch { status.textContent = "Could not complete browser login. Check the CLI and default browser."; }
    finally { link.replaceChildren(); }
  }), { primary: true });

  // "Not you?": sign out here, then sign in with the right account.
  const notYou = button("Not you?", () => {
    const d = dialog({ title: "Use another Swytchcode account?", body: [
      el("p", {}, "This signs ", el("code", {}, S.doctor?.session ?? "this account"), " out of Swytchcode on this device. Your Google accounts, plans and files are not changed."),
      el("p", { className: "quiet small" }, "Then sign in with the account you want."),
    ], actions: [button("Sign out", async ev => busy(ev.currentTarget, async () => {
      try {
        await quiet("swytchcode_logout");
        d.close();
        await refresh();
        status.textContent = "Signed out. Sign in with the account you want.";
      } catch (e) { status.textContent = String(e); d.close(); }
    }), { primary: true }), button("Cancel", () => d.close())] });
  }, { flat: true });

  const forgetKey = button("Forget saved key", ev => busy(ev.currentTarget, async () => {
    await call("clear_token");
    await refresh();
    status.textContent = "Saved key removed.";
  }), { flat: true });

  const paint = d => {
    cli.hidden = !!d.cli;
    cli.replaceChildren(chip("bad", "Swytchcode CLI not found"), el("code", { className: "grow quiet" }, "npm i -g swytchcode"),
      button("Check again", ev => busy(ev.currentTarget, refresh)));
    const items = [];
    if (d.session) items.push(chip("ok", "Signed in"), el("code", { className: "grow quiet" }, d.session), notYou);
    else if (d.token || d.environment) items.push(chip("ok", d.token ? "API key saved" : "API key from environment"), el("span", { className: "grow" }));
    else items.push(chip("bad", "Not signed in"), el("span", { className: "grow quiet small" }, "Sign in once in your browser."));
    if (d.token) items.push(forgetKey);
    who.replaceChildren(...items);
    signIn.hidden = !!(d.session || d.token || d.environment);
    key.placeholder = d.token ? "A key is saved. Paste a new one to replace it." : "Paste your Swytchcode API key";
    keyBox.open = keyBox.open || (!!d.token && !d.session);
  };
  paint(S.doctor ?? {});

  const view = el("div", { className: "field" }, cli, who, el("div", { className: "row" }, signIn, link), keyBox);
  return { view, key, refresh };
}
