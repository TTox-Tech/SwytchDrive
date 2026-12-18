import { el, button, quiet, busy, dialog, listen } from "./ui.js";

const endpoints = { hermes: "127.0.0.1:8642", openclaw: "127.0.0.1:18789" };

// Manual: Hermes chats and previews; you pick and start. Agentic: Hermes uses SwytchDrive's
// own tools to scan and draft a copy plan, then asks. Only your Approve starts a move.
export const agenticMode = () => localStorage.getItem("assistant-mode") === "agentic";

function modeChoice(onChange) {
  const box = el("fieldset", { className: "field" }, el("legend", {}, "How Hermes works"));
  for (const [value, label, help] of [
    ["manual", "Manual", "Hermes answers and previews. You pick files and start the move."],
    ["agentic", "Agentic", "Hermes scans, drafts a copy plan and asks to move. You approve here (and on Telegram, if on). It can't delete."]]) {
    const input = el("input", { type: "radio", name: "assistant-mode", value, checked: agenticMode() === (value === "agentic") });
    input.onchange = () => { localStorage.setItem("assistant-mode", value); onChange(); };
    box.append(el("label", { className: "row" }, input, el("span", {}, el("strong", {}, label), " · ", help)));
  }
  return box;
}

// One explicit probe. Never carry a draft secret or a result across providers.
export function gatewayCheck(key) {
  const endpoint = el("code", { className: "quiet" });
  const status = el("small", { role: "status" });
  let selected, revision = 0, lookup = 0;
  const cli = el("small", { role: "status" });
  const install = button("Install", async ev => {
    const current = revision;
    cli.textContent = "Review the installer permissions. Setup may take a few minutes.";
    await busy(ev.currentTarget, async () => {
      try {
        await quiet("assistant_install", { which: selected });
        if (revision === current) await detect();
      } catch {
        if (revision === current) cli.textContent = "Installation cancelled or incomplete. See assistant-install.log in the SwytchDrive data folder.";
      }
    });
  });
  const startGateway = async current => {
    status.textContent = "Starting the local Hermes gateway…";
    await quiet("start_hermes", { agentic: agenticMode() });
    for (let i = 0; i < 45 && current === revision; i++) {
      if (await quiet("agent_port_open", { which: "hermes" })) {
        if (current !== revision) return;
        status.textContent = "Port open. Test the connection before chatting.";
        await refresh();
        return;
      }
      await new Promise(resolve => setTimeout(resolve, 1000));
    }
    if (current === revision) status.textContent = "Still unavailable. Check Hermes and try again.";
  };
  const start = button("Start Hermes", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    try { await startGateway(current); }
    catch { if (current === revision) status.textContent = "Check the local port. If Hermes is already running, test the saved key. Otherwise sign in first."; }
  }));
  const stop = button("Stop Hermes", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    try {
      const stopped = await quiet("stop_hermes");
      if (current === revision) status.textContent = stopped ? "Hermes stopped." : "No gateway started by SwytchDrive is running.";
    } catch { if (current === revision) status.textContent = "Could not stop Hermes. Check running processes."; }
  }));
  // VM image: Hermes signs in with a device code. Open the page on any device and enter the code.
  const device = el("div", { className: "box", hidden: true, role: "status" });
  listen("hermes-device-code", ({ payload }) => {
    device.hidden = !payload;
    if (payload) device.replaceChildren(
      el("p", {}, "On your phone or laptop, open ", el("code", {}, payload.page), " and enter this code:"),
      el("p", { className: "lead" }, el("code", {}, payload.code)),
      el("small", {}, "Only enter it on that OpenAI page. Waiting for you to finish there…"));
  });
  const login = button("Sign in with ChatGPT", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    try {
      status.textContent = "Finish ChatGPT sign-in in your browser (or with the code below). Return here when done.";
      await quiet("hermes_sign_in");
      if (current !== revision) return;
      const open = await quiet("agent_port_open", { which: "hermes" });
      if (current !== revision) return;
      if (!open) await startGateway(current);
      else status.textContent = "Sign-in complete. Test the running gateway.";
    } catch {
      if (current === revision) status.textContent = "Setup incomplete. Close other browser sign-ins, check the gateway and retry.";
    }
  }));
  // Gemini API key: Hermes runs on Gemini instead of the ChatGPT sign-in. Stored in the keychain.
  const gemKey = el("input", { type: "password", autocomplete: "off", placeholder: "Gemini API key (AI Studio)", "aria-label": "Gemini API key" });
  const gemState = el("small", { role: "status" });
  const gemShow = async () => {
    try {
      const saved = await quiet("gemini_key_status");
      gemState.textContent = saved ? "Hermes uses Gemini (gemini-3.8-flash). Restart Hermes after a change."
        : "Hermes uses your ChatGPT sign-in. Save a Gemini key to switch.";
      gemForget.hidden = !saved;
    } catch { gemState.textContent = "Key storage unavailable."; }
  };
  const gemSave = button("Use Gemini key", ev => busy(ev.currentTarget, async () => {
    try {
      await quiet("save_gemini_key", { key: gemKey.value });
      gemKey.value = "";
      await gemShow();
      status.textContent = "Gemini key saved. Stop and start Hermes to apply it.";
    } catch { gemState.textContent = "Not saved. Paste the full key from Google AI Studio."; }
  }));
  const gemForget = button("Forget Gemini key", ev => busy(ev.currentTarget, async () => {
    try { await quiet("forget_gemini_key"); await gemShow(); } catch { gemState.textContent = "Could not remove the key."; }
  }));
  const gemini = el("div", { className: "field" }, el("div", { className: "row" }, gemKey, gemSave, gemForget), gemState);
  const detect = async () => {
    const request = ++lookup;
    const current = revision;
    install.hidden = login.hidden = start.hidden = stop.hidden = true;
    cli.textContent = "Looking for the selected CLI…";
    try {
      const [found, supported] = await quiet("assistant_cli", { which: selected });
      if (revision !== current || request !== lookup) return;
      stop.hidden = start.hidden = login.hidden = selected !== "hermes" || !found || !supported;
      install.hidden = found || !supported;
      cli.textContent = found ? "CLI found. Use your saved connection or sign in."
        : supported ? "CLI not found. Install the stable release after reviewing permissions."
        : "CLI not found. Use the official install guide where the app runs.";
    } catch {
      if (revision === current && request === lookup) cli.textContent = "Could not check the CLI.";
    }
  };
  const recheck = button("Recheck CLI", ev => busy(ev.currentTarget, detect));
  const check = button("Check local port", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    status.textContent = "Checking…";
    try {
      const open = await quiet("agent_port_open", { which: selected });
      if (current === revision) status.textContent = open
        ? "Port open. Verify the service before entering a key. Authentication and model access are untested."
        : "Port unavailable. Start the selected gateway where SwytchDrive runs, or continue without AI.";
    } catch {
      if (current === revision) status.textContent = "Could not check this port.";
    }
  }));
  const stored = el("small", { role: "status" });
  const forget = button("Forget saved key", () => {
    const current = revision, which = selected;
    const d = dialog({ title: "Forget this gateway key?", body: [
      el("p", {}, "Only the saved " + which + " key on this device will be removed. The service and your other credentials remain unchanged.")
    ], actions: [button("Cancel", () => d.close()), button("Forget key", async () => {
      d.close();
      if (revision !== current) return;
      try {
        await quiet("forget_agent_key", { which });
        if (revision === current) { key.value = ""; status.textContent = ""; refresh(); }
      } catch { if (revision === current) status.textContent = "Could not remove the key. Check storage and active tasks."; }
    })] });
  });
  const test = button("Test saved connection", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    if (key.value) { status.textContent = "Save your replacement key before testing."; return; }
    status.textContent = "Waiting for a model reply…";
    try {
      await quiet("test_agent", { which: selected });
      if (current === revision) status.textContent = "Model replied as expected. Tool permissions remain unverified.";
    } catch {
      if (current === revision) status.textContent = "No expected reply. Check the local service, saved key, HTTP endpoint and model.";
    }
  }));
  const refresh = async () => {
    const current = ++revision;
    test.hidden = forget.hidden = true;
    stored.textContent = "Checking key storage…";
    try {
      const saved = await quiet("agent_key_status", { which: selected });
      if (current !== revision) return;
      test.hidden = forget.hidden = !saved;
      stored.textContent = saved ? "Key saved. Enter a new key to replace it." : "No saved gateway key.";
    } catch { if (current === revision) stored.textContent = "Key storage unavailable."; }
  };
  const advanced = el("details", {}, el("summary", {}, "Connection details & gateway key"), endpoint,
    el("div", { className: "row" }, recheck, check), key, forget,
    el("small", {}, "For an existing gateway only. Never enter a ChatGPT password or an OAuth code here."));
  const mode = modeChoice(() => { status.textContent = "Mode saved. Stop and start Hermes to apply it."; });
  const field = el("div", { className: "field" }, mode, cli,
    el("div", { className: "row" }, install, login, start, stop), device, gemini, status, stored,
    el("div", { className: "row" }, test), advanced,
    el("small", {}, "Port check sends no key or prompt. Testing sends the saved key and a fixed READY prompt to the local gateway. It may use a paid cloud model. SwytchDrive runs Hermes in its own profile: no tools in Manual, only SwytchDrive's tools in Agentic."));
  return { field, refresh, select(value) {
    if (selected === value) return;
    selected = value;
    revision++;
    key.value = "";
    status.textContent = "";
    field.hidden = !endpoints[value];
    mode.hidden = gemini.hidden = value !== "hermes";
    if (value === "hermes") gemShow();
    install.textContent = value === "hermes" ? "Install Hermes" : "Install OpenClaw";
    advanced.open = false;
    if (!field.hidden) { refresh(); detect(); }
    endpoint.textContent = field.hidden ? "" : `http://${endpoints[value]}/v1`;
  }};
}
