import { el, button, chip, quiet, busy, dialog, listen } from "./ui.js";
import { S, setMode } from "./state.js";
import { t } from "./strings.js";

const endpoints = { hermes: "127.0.0.1:8642", openclaw: "127.0.0.1:18789" };

// Agentic: the chat is open and the assistant works with SwytchDrive's own tools (scan, draft a
// plan, ask questions, ask you to approve). Manual: no chat anywhere; you use the screens.
// Default is Agentic once an assistant is picked: that is why people pick one.
export const agenticMode = () => S.view !== "manual";
/** The chat exists only with an assistant in Agentic mode. */
export const chatOn = () => !!{ hermes: 1, openclaw: 1 }[S.assistant] && agenticMode();

function modeChoice(onChange) {
  const box = el("fieldset", { className: "field" }, el("legend", {}, "How you work"));
  for (const [value, label, help] of [
    ["agentic", "Agentic", "Chat. The assistant checks what is set up, asks for what is missing, scans and drafts a plan. Every move waits for your Approve."],
    ["manual", "Manual", "No chat. You use the screens: Connect, Scan, Plan, Move, Verify."]]) {
    const input = el("input", { type: "radio", name: "assistant-mode", value, checked: agenticMode() === (value === "agentic") });
    input.onchange = () => { setMode(value); onChange(value); };
    box.append(el("label", { style: "display:flex;gap:10px;align-items:baseline;cursor:pointer" }, input, el("span", {}, el("strong", {}, label), " · ", help)));
  }
  return box;
}

// One assistant block for onboarding and Settings. Plain answers first (installed? signed in?),
// one button for the next step, everything else under "Advanced". Never carries a draft secret
// or a result across providers.
export function gatewayCheck(key, { inSetup = false } = {}) {
  let selected, revision = 0, hermes = null;
  const status = el("small", { role: "status" });
  const install = button("Install", async ev => {
    const current = revision;
    status.textContent = "Review the installer permissions. Setup may take a few minutes.";
    await busy(ev.currentTarget, async () => {
      try {
        await quiet("assistant_install", { which: selected });
        if (revision === current) { status.textContent = ""; await refresh(); }
      } catch {
        if (revision === current) status.textContent = "Installation cancelled or incomplete. See assistant-install.log in the SwytchDrive data folder.";
      }
    });
  });
  const found = el("div", { className: "row" });
  const account = el("div", { className: "row" });

  // Hermes starts by itself when you continue; Start/Stop stay under Advanced.
  const startGateway = async current => {
    status.textContent = "Starting Hermes…";
    await quiet("start_hermes", { agentic: agenticMode() });
    for (let i = 0; i < 45 && current === revision; i++) {
      if (await quiet("agent_port_open", { which: "hermes" })) {
        if (current === revision) { status.textContent = "Hermes is running."; await refresh(); }
        return true;
      }
      await new Promise(resolve => setTimeout(resolve, 1000));
    }
    if (current === revision) status.textContent = "Hermes did not start. Open Advanced and try Start Hermes.";
    return false;
  };
  const start = button("Start Hermes", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    try { await startGateway(current); }
    catch { if (current === revision) status.textContent = "Could not start Hermes. If it is already running, test the connection."; }
  }));
  const stop = button("Stop Hermes", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    try {
      const stopped = await quiet("stop_hermes");
      if (current === revision) { status.textContent = stopped ? "Hermes stopped." : "No Hermes started by SwytchDrive is running."; await refresh(); }
    } catch { if (current === revision) status.textContent = "Could not stop Hermes. Check running processes."; }
  }));

  // VM image: Hermes signs in with a device code. Open the page on any device and enter the code.
  const device = el("div", { className: "box", hidden: true, role: "status" });
  listen("hermes-device-code", ({ payload }) => {
    device.hidden = !payload;
    if (payload) device.replaceChildren(
      payload.opened
        ? el("p", {}, t("agent.codePageOpened"))
        : el("p", {}, "On your phone or laptop, open ", el("code", {}, payload.page), " and enter this code:"),
      el("p", { className: "lead" }, el("code", {}, payload.code)),
      el("small", {}, "Only enter it on that OpenAI page. Waiting for you to finish there…"));
  });
  const login = button("Sign in with ChatGPT", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    try {
      status.textContent = "Finish the ChatGPT sign-in in your browser (or with the code below).";
      await quiet("hermes_sign_in");
      if (current === revision) { status.textContent = "Signed in to ChatGPT."; await refresh(); }
    } catch {
      if (current === revision) status.textContent = "Sign-in did not finish. Close other sign-in tabs and retry.";
    }
  }), { primary: true });

  // Gemini instead of ChatGPT. The key stays in the keychain and goes to Hermes only.
  const gemKey = el("input", { type: "password", autocomplete: "off", placeholder: "Gemini API key (AI Studio)", "aria-label": "Gemini API key" });
  const gemSave = button("Use Gemini", ev => busy(ev.currentTarget, async () => {
    try {
      await quiet("save_gemini_key", { key: gemKey.value });
      gemKey.value = "";
      status.textContent = hermes?.running ? "Gemini saved. Stop and start Hermes (Advanced) to switch." : "Gemini saved.";
      await refresh();
    } catch { status.textContent = "Not saved. Paste the full key from Google AI Studio."; }
  }));
  const gemForget = button("Use ChatGPT instead", ev => busy(ev.currentTarget, async () => {
    try { await quiet("forget_gemini_key"); status.textContent = "Gemini key removed."; await refresh(); }
    catch { status.textContent = "Could not remove the key."; }
  }), { flat: true });
  const gemini = el("details", {}, el("summary", {}, "Use a Gemini API key instead"),
    el("div", { className: "row" }, gemKey, gemSave), el("small", {}, "Hermes then runs on Gemini (gemini-3.8-flash) instead of ChatGPT."));

  // Advanced: only for people who run their own gateway or want to check it by hand.
  const endpoint = el("code", { className: "quiet" });
  const check = button("Check local port", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    status.textContent = "Checking…";
    try {
      const open = await quiet("agent_port_open", { which: selected });
      if (current === revision) status.textContent = open
        ? "Port open. Test the connection to confirm a model answers."
        : "Port unavailable. Start the gateway where SwytchDrive runs, or continue without AI.";
    } catch { if (current === revision) status.textContent = "Could not check this port."; }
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
  const test = button("Test connection", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    if (key.value) { status.textContent = "Save your replacement key before testing."; return; }
    status.textContent = "Waiting for a model reply…";
    try {
      await quiet("test_agent", { which: selected });
      if (current === revision) status.textContent = "Model replied as expected.";
    } catch {
      if (current === revision) status.textContent = "No reply. Check that the gateway runs and the saved key matches.";
    }
  }));
  const keyField = el("div", { className: "field" }, el("span", { className: "label" }, "Gateway key"), key, forget, stored,
    el("small", {}, "Only for a gateway you run yourself. Never enter a ChatGPT password here."));
  const lifecycle = el("div", { className: "row" }, start, stop);
  const advanced = el("details", {}, el("summary", {}, "Advanced"), endpoint, lifecycle,
    el("div", { className: "row" }, check, test), keyField,
    el("small", {}, "Port check sends nothing. Test sends a fixed READY prompt, which may use a paid model."));
  // A running Hermes is restarted so the mode applies at once. Manual needs no Hermes at all.
  const mode = modeChoice(async value => {
    if (selected !== "hermes" || !hermes?.running) { status.textContent = "Mode saved."; return; }
    const current = revision;
    try {
      await quiet("stop_hermes");
      if (value === "agentic") await startGateway(current);
      else if (current === revision) { status.textContent = "Mode saved. Hermes stopped: Manual has no chat."; await refresh(); }
    } catch { if (current === revision) status.textContent = "Mode saved. Restart Hermes under Advanced to apply it."; }
  });

  const field = el("div", { className: "field" }, found, account, device, gemini, mode, status, advanced);

  // Only for a Hermes this app started: whether it runs in the sandbox, and why not.
  const lockdown = h => {
    if (!h.running || !h.sandbox) return [];
    if (h.sandbox.state === "sandboxed") return [chip("ok", "Sandboxed"), el("span", { className: "quiet small" }, "It cannot see your SwytchDrive data, Swytchcode sign-in or keychain.")];
    return [chip("info", "Not sandboxed"), el("span", { className: "quiet small" }, `${h.sandbox.why}. Its tools still go through SwytchDrive, and no secret is in its environment. Install bubblewrap to lock it down further.`)];
  };

  const paintHermes = h => {
    hermes = h;
    found.replaceChildren(...(h.installed
      ? [chip("ok", "Hermes found"), h.running ? chip("ok", "Running") : el("span", { className: "quiet small" }, !agenticMode() ? "Not needed in Manual." : inSetup ? "Starts when you continue." : "Starts when you save."), ...lockdown(h)]
      : [chip("bad", "Hermes not installed"), install]));
    install.textContent = "Install Hermes";
    const items = [];
    if (h.gemini) items.push(chip("ok", "Gemini API key"), gemForget);
    else if (h.signed_in === "hermes") items.push(chip("ok", "ChatGPT"), el("span", { className: "quiet small" }, "Using the sign-in you already made in Hermes."));
    else if (h.signed_in === "app") items.push(chip("ok", "ChatGPT"), el("span", { className: "quiet small" }, "Signed in."));
    else if (h.installed) items.push(login, el("span", { className: "quiet small" }, "One time. Uses your ChatGPT plan."));
    account.replaceChildren(...items);
    account.hidden = !items.length;
    gemini.hidden = h.gemini || !h.installed;
    if (h.gemini || h.signed_in) device.hidden = true;
    stop.disabled = !h.running;
    start.disabled = h.running || !h.installed || !(h.gemini || h.signed_in);
  };

  const refresh = async () => {
    const current = ++revision;
    stored.textContent = "Checking key storage…";
    try {
      const saved = await quiet("agent_key_status", { which: selected });
      if (current !== revision) return;
      test.hidden = forget.hidden = !saved;
      stored.textContent = saved ? "Key saved. Enter a new key to replace it." : "No saved gateway key.";
    } catch { if (current === revision) stored.textContent = "Key storage unavailable."; }
    if (selected === "hermes") {
      try {
        const h = await quiet("hermes_status");
        if (current === revision) paintHermes(h);
      } catch { if (current === revision) status.textContent = "Could not check Hermes."; }
    } else if (selected === "openclaw") {
      try {
        const [present, supported] = await quiet("assistant_cli", { which: selected });
        if (current !== revision) return;
        install.textContent = "Install OpenClaw";
        found.replaceChildren(...(present ? [chip("ok", "OpenClaw found")] : [chip("bad", "OpenClaw not installed"), supported ? install : el("small", {}, "Use the official install guide.")]));
      } catch { if (current === revision) found.replaceChildren(el("small", {}, "Could not check for OpenClaw.")); }
    }
  };

  return { field, refresh,
    /** Hermes only: start it when it is set up and not running. Returns without waiting. */
    ensureRunning() {
      if (!agenticMode() || selected !== "hermes" || !hermes?.installed || hermes.running || !(hermes.gemini || hermes.signed_in)) return;
      startGateway(revision).catch(() => {});
    },
    select(value) {
      if (selected === value) return;
      selected = value;
      revision++;
      hermes = null;
      key.value = "";
      status.textContent = "";
      found.replaceChildren();
      account.replaceChildren();
      field.hidden = !endpoints[value];
      const isHermes = value === "hermes";
      mode.hidden = inSetup || !endpoints[value];  // Setup already asked
      gemini.hidden = lifecycle.hidden = !isHermes;
      // Setup asks only which assistant and how you work. Start/Stop and checks live in Settings.
      advanced.hidden = inSetup;
      account.hidden = device.hidden = !isHermes;
      // OpenClaw has no sign-in of its own: its gateway key is the setup, so show it up front.
      if (isHermes) advanced.append(keyField); else field.insertBefore(keyField, status);
      advanced.open = false;
      endpoint.textContent = field.hidden ? "" : `http://${endpoints[value]}/v1`;
      if (!field.hidden) refresh();
    } };
}

/** App launch: the app stops the Hermes it started when it closes, so Agentic chat would find
 * nobody listening after a restart. Start it again when it is set up. Never waits, never asks. */
export async function autoStartHermes() {
  if (S.assistant !== "hermes" || !chatOn()) return;
  try {
    const h = await quiet("hermes_status");
    if (!h.installed || h.running || !(h.gemini || h.signed_in)) return;
    await quiet("start_hermes", { agentic: true });
  } catch { /* the chat shows "Hermes isn't running" with a Start button */ }
}

/** What the agent's model sees, in one line. Shown in Setup and Settings (SE-7). */
export function seesLine() {
  return S.privateNames
    ? "Private names is on: the agent's model (run by your AI provider) sees your messages, account emails, counts, sizes and kinds of items, never file or folder names. Keys, tokens and file contents never reach it."
    : "The agent's model (run by your AI provider) sees your messages, account emails, counts, sizes, and file and folder names when it lists them. Keys, tokens and file contents never reach it. Turn on Private names to keep names on this computer.";
}

/** The Private names switch. Saved in the app's settings; the agent's next tool call follows it. */
export function privateNamesSwitch(onChange) {
  const input = el("input", { type: "checkbox", role: "switch", id: "private-names", checked: S.privateNames });
  const note = el("small", { role: "status" });
  input.onchange = async () => {
    const want = input.checked;
    input.disabled = true;
    try {
      const s = await quiet("save_private_names", { on: want });
      S.privateNames = !!s.private_names;
      note.textContent = S.privateNames ? "Saved. The agent now sees refs, kinds and sizes only." : "Saved. The agent sees names again when it lists folders.";
    } catch {
      input.checked = S.privateNames;
      note.textContent = "Not saved. Check the data folder and try again.";
    }
    input.disabled = false;
    onChange?.();
  };
  return el("div", { className: "field" },
    el("label", { className: "row" }, input, el("span", {}, "Private names"), el("small", { className: "quiet" }, " · the agent never sees file or folder names")),
    note);
}
