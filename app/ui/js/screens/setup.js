// 1. First run: two questions only. Which Swytchcode account, and which assistant (and how you
// work with it). Workspace, device details, Start/Stop and the Drive app live in Settings.
// Google accounts and storage pairs are set up inside the app, by chat or on Connect.
import { el, button, call, quiet, busy } from "../ui.js";
import { S, setAssistant } from "../state.js";
import { gatewayCheck, agenticMode, privateNamesSwitch, seesLine } from "../gateway.js";
import { swytchcodeAccount } from "../account.js";
import { go } from "../app.js";

export default {
  hint: "Nothing is read from Google until setup is done.",
  async render(main) {
    const status = el("p", { role: "status", className: "small" });
    const account = swytchcodeAccount(status);
    const key = account.key;

    const agentKey = el("input", { type: "password", autocomplete: "off", ariaLabel: "Assistant gateway key", placeholder: "Gateway key" });
    const gateway = gatewayCheck(agentKey, { inSetup: true });
    const radios = [["none", "None", "Screens only"], ["hermes", "Hermes", "Recommended"], ["openclaw", "OpenClaw", ""]].map(([v, label, sub]) =>
      el("label", {}, el("input", { type: "radio", name: "assistant", value: v, checked: S.assistant === v }), label, sub ? el("small", { className: "quiet" }, ` · ${sub}`) : ""));
    // SE-7: say plainly what the agent's model sees, and offer to keep names private.
    const sees = el("p", { className: "small", id: "agent-sees" });
    const privacy = el("div", {}, sees, privateNamesSwitch(() => (sees.textContent = seesLine())));
    const syncAgent = () => {
      const v = radios.map(l => l.firstChild).find(r => r.checked).value;
      gateway.select(v);
      sees.textContent = seesLine();
      privacy.hidden = v === "none";
      return v;
    };
    radios.forEach(l => (l.firstChild.onchange = syncAgent));
    syncAgent();

    // The installed rules come from another SwytchDrive version (or were edited). Offer one
    // explicit way out: keep a backup, install this version's pack, run setup again with the
    // same answers (a pasted key stays in this closure only, never back in the page).
    const offerReplace = retry => {
      const replace = button("Back up old rules and use this version's", async ev => busy(ev.currentTarget, async () => {
        try {
          const backup = await quiet("replace_policy_pack");
          status.replaceChildren(backup ? `Old rules saved as backups/${backup}. Finishing setup…` : "Finishing setup…");
        } catch (err) { status.textContent = String(err); return; }
        await retry();
      }), { primary: true });
      status.replaceChildren(
        el("p", {}, "The installed policy pack is from another SwytchDrive version, or it was edited. Setup will not overwrite it on its own."),
        el("div", { className: "row" }, replace));
    };
    // Saves the assistant choice; Agentic opens the chat (Hermes starts in the background), Manual opens Connect.
    const finish = async v => {
      if (v !== "none" && agentKey.value.trim()) await call("save_agent_key", { which: v, key: agentKey.value });
      agentKey.value = "";
      setAssistant(v);
      gateway.ensureRunning();
      go(v !== "none" && agenticMode() ? "console" : "accounts");
    };
    const runSetup = async token => {
      try {
        status.textContent = "Installing methods and policies, then checking access…";
        await quiet("setup", { token, workspaceName: null });
        await account.refresh();
        if (!S.doctor.configured || !(S.doctor.token || S.doctor.environment || (!token && S.doctor.session))) {
          status.textContent = "Setup incomplete. Check the Swytchcode account above.";
          return;
        }
        await finish(syncAgent());
      } catch (e) {
        if (String(e).startsWith("Policy pack differs.")) return offerReplace(() => runSetup(token));
        status.textContent = /^(Workspace selection failed|Check the API key format|Project setup failed|Check the project workspace|Tenant status failed|Unlock credential storage|Device busy)\./.test(String(e))
          ? String(e) : "Setup could not finish. Check access and credential storage, then check again.";
      }
    };
    const save = button("Continue", async ev => busy(ev.currentTarget, async () => {
      key.removeAttribute("aria-invalid");
      if (!S.doctor?.cli) { status.textContent = "Swytchcode CLI wasn't found. Install it and check again."; return; }
      if (!key.value.trim() && !S.doctor?.token && !S.doctor?.environment && !S.doctor?.session) { status.textContent = "Sign in with your browser, or paste a Swytchcode API key."; key.setAttribute("aria-invalid", "true"); key.focus(); return; }
      if (S.doctor.configured && !key.value.trim()) return finish(syncAgent());
      const token = key.value.trim() || null;
      key.value = "";
      await runSetup(token);
    }), { primary: true });

    main.append(el("div", { className: "setup" },
      el("div", { className: "identity" }, el("img", { src: "img/lockup.svg", alt: "SwytchDrive", width: 200 })),
      el("div", {}, el("span", { className: "label" }, "Setup"), el("h1", { id: "screen-title" }, "Set up SwytchDrive")),
      el("section", { className: "field" }, el("span", { className: "label" }, "1 · Swytchcode account"), account.view),
      el("fieldset", {}, el("legend", {}, "2 · Assistant"), el("div", { className: "radios" }, ...radios),
        el("small", {}, "Install and sign in to the assistant's own CLI once; SwytchDrive finds it. It never deletes."), gateway.field, privacy),
      el("div", { className: "row" }, el("p", { className: "grow quiet small" }, "Google accounts and storage come next, inside the app. Change any of this later in Settings."), save),
      status));
  },
};
