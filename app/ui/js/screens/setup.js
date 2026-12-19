// 1. First run: sign in to Swytchcode, optionally pick an assistant. A gate, not a rail destination.
// Plain answers first, one button for the next step; diagnostics and operator tools sit under Advanced.
import { connectionProblem, signInLink, el, button, chip, call, quiet, busy } from "../ui.js";
import { S, setAssistant } from "../state.js";
import { gatewayCheck } from "../gateway.js";
import { go } from "../app.js";

export default {
  hint: "Nothing is read from Google until setup is done.",
  async render(main) {
    const status = el("p", { role: "status", className: "small" });
    const cliRow = el("div", { className: "row" });
    const checks = el("div", { className: "inset field" });
    const workspace = el("input", { id: "workspace-name", maxLength: 128, autocomplete: "off", placeholder: "Existing workspace name" });
    const chooseWorkspace = el("div", { className: "field" },
      el("label", { for: "workspace-name" }, "Use an existing workspace"),
      workspace, el("small", {}, "Optional. Save links this project before installing methods. Leave blank for CLI defaults. No new workspace is requested by this field."));
    const showCli = d => {
      chooseWorkspace.hidden = !!d.workspace;
      checks.replaceChildren(
        el("span", { className: "label" }, [d.demo ? "Container" : "Device", d.runtime].filter(Boolean).join(" · ")),
        el("div", {}, `Workspace · ${d.workspace || "Not configured"}`),
        el("div", {}, `Drive methods missing · ${d.missing ?? "Unknown"} · Local setup ${d.configured ? "ready" : "incomplete"}`),
        el("div", {}, `Configured access · ${d.token ? "Saved key" : d.environment ? "Environment key" : d.session ? "Browser session" : "Required"}`),
        el("small", {}, "A pasted key replaces the saved key after setup and a tenant status check. A saved key overrides the environment key. Browser session status alone cannot confirm which credential the service used."),
        el("small", {}, "For tenant sign-in, confirm the workspace API key, effective policies and Google Drive OAuth app in Swytchcode. Browser login alone does not verify them."),
        ...(d.manual_login ? [el("small", {}, "Manual sign-in enabled. Open each private link once in your browser.")] : d.demo ? [el("small", {}, d.relay ? "Browser relay path present. Use swytchdrive-demo for automatic Drive links." : "No relay detected. Use the private link on your desktop.")] : []));
      checks.append(el("div", {}, `CLI · ${d.cli ?? "not found"}`));
      cliRow.hidden = !!d.cli;
      cliRow.replaceChildren(
        chip("bad", "Swytchcode CLI not found"),
        el("code", { className: "grow quiet" }, "Install it (npm i -g swytchcode), then check again."),
        button("Check again", async ev => busy(ev.currentTarget, async () => {
          status.textContent = "Checking the Swytchcode CLI…";
          S.doctor = await quiet("doctor");
          showWho(S.doctor);
          status.textContent = S.doctor.cli ? "" : "Swytchcode CLI wasn't found. Install it and check again.";
        })));
    };


    // Swytchcode access: browser sign-in (recommended) or an API key. A saved key wins over a sign-in.
    const who = el("div", { className: "row" });
    const showWho = d => {
      showCli(d);
      const items = [];
      if (d.session) items.push(chip("ok", "Signed in"), el("code", { className: "grow quiet" }, d.session));
      else if (d.token || d.environment) items.push(chip("ok", d.token ? "API key saved" : "API key from environment"), el("span", { className: "grow" }));
      else items.push(chip("bad", "Not signed in"), el("span", { className: "grow quiet small" }, "Sign in once in your browser."));
      if (d.token) items.push(button("Forget saved key", async ev => busy(ev.currentTarget, async () => {
        await call("clear_token");
        S.doctor = await quiet("doctor");
        showWho(S.doctor);
        key.placeholder = "Paste your Swytchcode API key";
        status.textContent = "Saved key removed. Check the active access method above.";
      })));
      who.replaceChildren(...items);
      signIn.hidden = !!(d.session || d.token || d.environment);
    };
    const link = el("div", { className: "grow" });
    const signIn = button("Sign in with browser", async ev => busy(ev.currentTarget, async () => {
      status.textContent = "Starting Swytchcode sign-in…";
      try {
        const pending = await quiet("swytchcode_login");
        if (!pending) { S.doctor = await quiet("doctor"); showWho(S.doctor); status.textContent = "This device is already signed in to Swytchcode."; return; }
        if (pending.manual) link.replaceChildren(signInLink(pending.manual));
        status.textContent = "Approve the sign-in in your browser.";
        const until = Date.now() + 10 * 60 * 1000;
        while (Date.now() < until) {
          await new Promise(resolve => setTimeout(resolve, 3000));
          if (!main.isConnected) return;
          if (!await quiet("swytchcode_session")) continue;
          S.doctor = await quiet("doctor");
          showWho(S.doctor);
          status.textContent = S.doctor.token || S.doctor.environment ? "Signed in. A key is also configured." : "Signed in to Swytchcode.";
          return;
        }
        status.textContent = "Sign-in timed out. Try again.";
      } catch { status.textContent = "Could not complete browser login. Check the CLI and default browser."; }
      finally { link.replaceChildren(); }
    }));
    showWho(S.doctor ?? {});

    const key = el("input", { id: "sc-key", type: "password", autocomplete: "off", spellcheck: false, placeholder: S.doctor?.token ? "A key is saved. Paste a new one to replace it." : "Paste your Swytchcode API key", ariaDescribedby: "sc-key-hint" });
    const toggle = button("Show", () => { const hidden = key.type === "password"; key.type = hidden ? "text" : "password"; toggle.textContent = hidden ? "Hide" : "Show"; });
    toggle.setAttribute("aria-controls", "sc-key");

    const agentKey = el("input", { type: "password", autocomplete: "off", ariaLabel: "Assistant gateway key", placeholder: "Gateway key" });
    const gateway = gatewayCheck(agentKey);
    const radios = ["none", "hermes", "openclaw"].map(v => el("label", {}, el("input", { type: "radio", name: "assistant", value: v, checked: S.assistant === v }), { none: "None", hermes: "Hermes", openclaw: "OpenClaw" }[v]));
    const syncAgent = () => {
      const v = radios.map(l => l.firstChild).find(r => r.checked).value;
      gateway.select(v);
      return v;
    };
    radios.forEach(l => (l.firstChild.onchange = syncAgent));
    syncAgent();

    const operator = el("div", { role: "status", className: "small" });
    const provider = el("details", { className: "inset" },
      el("summary", {}, "Workspace operator: Google Drive app setup"),
      el("p", {}, "Not needed to move your files. Only for the person who runs the Swytchcode workspace: it authorizes the workspace's own Google Drive app. Accounts A and B are connected in the next step."),
      button("Start operator authorization", async ev => busy(ev.currentTarget, async () => {
        if (!S.doctor?.configured || key.value.trim() || (!S.doctor.workspace && workspace.value.trim())) {
          operator.textContent = "Save setup first, then return via Settings → Review setup.";
          return;
        }
        operator.textContent = "Requesting a single-use link…";
        try {
          const url = await quiet("operator_login");
          operator.replaceChildren(url ? signInLink(url) : el("p", {}, "Sent to your browser. Complete workspace authorization there. This does not connect A or B."));
        } catch (err) { operator.textContent = connectionProblem(err); }
      })), operator);

    // The installed rules come from another SwytchDrive version (or were edited). Offer one
    // explicit way out: keep a backup, install this version's pack, run setup again.
    const offerReplace = save => {
      const replace = button("Back up old rules and use this version's", async ev => busy(ev.currentTarget, async () => {
        try {
          const backup = await quiet("replace_policy_pack");
          status.replaceChildren(backup ? `Old rules saved as backups/${backup}. Finishing setup…` : "Finishing setup…");
          save.click();
        } catch (err) { status.textContent = String(err); }
      }), { primary: true });
      status.replaceChildren(
        el("p", {}, "The installed policy pack is from another SwytchDrive version, or it was edited. Setup will not overwrite it on its own."),
        el("div", { className: "row" }, replace));
    };
    // Saves the assistant choice, starts Hermes in the background when it is ready, moves on.
    const finish = async v => {
      if (v !== "none" && agentKey.value.trim()) await call("save_agent_key", { which: v, key: agentKey.value });
      agentKey.value = "";
      setAssistant(v);
      gateway.ensureRunning();
      go("accounts");
    };
    const save = button("Continue", async ev => busy(ev.currentTarget, async () => {
      key.removeAttribute("aria-invalid");
      if (!S.doctor?.cli) { status.textContent = "Swytchcode CLI wasn't found. Install it and check again."; return; }
      if (!key.value.trim() && !S.doctor?.token && !S.doctor?.environment && !S.doctor?.session) { status.textContent = "Sign in with your browser, or paste a Swytchcode API key."; key.setAttribute("aria-invalid", "true"); key.focus(); return; }
      const v0 = syncAgent();
      const unchanged = S.doctor.configured && !key.value.trim() && !(!S.doctor.workspace && workspace.value.trim())
        && (S.doctor.token || S.doctor.environment || S.doctor.session);
      if (unchanged) return finish(v0);
      try {
        status.textContent = "Installing methods and policies, then checking access…";
        const token = key.value.trim() || null;
        key.value = "";
        await quiet("setup", { token, workspaceName: S.doctor.workspace ? null : workspace.value.trim() || null });
        S.doctor = await quiet("doctor");
        showWho(S.doctor);
        if (!S.doctor.configured || !(S.doctor.token || S.doctor.environment || (!token && S.doctor.session))) {
          status.textContent = "Setup incomplete. Review access and workspace above.";
          return;
        }
        await finish(syncAgent());
      } catch (e) {
        if (String(e).startsWith("Policy pack differs.")) return offerReplace(ev.currentTarget);
        status.textContent = /^(Workspace selection failed|Check the API key format|Project setup failed|Check the project workspace|Tenant status failed|Unlock credential storage|Device busy)\./.test(String(e))
          ? String(e) : "Setup could not finish. Check access and credential storage, then check again.";
      }
    }), { primary: true });
    save.className = "primary";

    main.append(el("div", { className: "setup" },
      el("div", { className: "identity" }, el("img", { src: "img/lockup.svg", alt: "SwytchDrive", width: 200 })),
      el("div", {}, el("span", { className: "label" }, "Setup"), el("h1", { id: "screen-title" }, "Set up SwytchDrive")),
      el("section", { className: "field" }, el("span", { className: "label" }, "1 · Swytchcode"), cliRow, who, el("div", { className: "row" }, signIn, link),
        el("details", { open: !!S.doctor?.token }, el("summary", {}, "Use an API key instead"),
          el("div", { className: "inline" }, key, toggle), el("small", { id: "sc-key-hint" }, "A workspace key from Swytchcode. Kept in the OS keychain (or the encrypted demo volume)."))),
      el("fieldset", {}, el("legend", {}, "2 · AI assistant (optional)"), el("div", { className: "radios" }, ...radios), el("small", {}, "It can propose plans and ask you to approve. It never deletes."), gateway.field),
      el("div", { className: "row" }, el("p", { className: "grow quiet small" }, "Next: connect the two Google accounts."), save),
      status,
      el("details", {}, el("summary", {}, "Device details and workspace operator"), checks, chooseWorkspace, provider)));
  },
};
