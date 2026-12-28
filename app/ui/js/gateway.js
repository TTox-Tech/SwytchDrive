// The agent on this computer: Hermes or OpenClaw. Setup and Settings share these steps. No key or
// result of one agent is ever shown for the other, and a typed key leaves the page once it is saved.
import { el, button, chip, quiet, busy, confirm, listen } from "./ui.js";
import { S, setMode } from "./state.js";
import { showProblem } from "./problem.js";
import { t } from "./strings.js";

export const AGENTS = { hermes: "Hermes", openclaw: "OpenClaw" };

// Agentic: the chat is open and the assistant works with SwytchDrive's own tools (scan, draft a
// plan, ask questions, ask you to approve). Manual: no chat anywhere; you use the screens.
// Default is Agentic once an assistant is picked: that is why people pick one.
export const agenticMode = () => S.view !== "manual";
/** The chat exists only with an assistant in Agentic mode. */
export const chatOn = () => !!AGENTS[S.assistant] && agenticMode();

export const canStart = h => !!h?.installed && !h.running && !!(h.gemini || h.signed_in);

/** Start Hermes and wait until it answers. Throws a sentence the person can act on. */
export async function startHermes() {
  try { await quiet("start_hermes", { agentic: agenticMode() }); } catch { throw t("agent.startFailed"); }
  for (let i = 0; i < 45; i++) {
    if (await quiet("agent_port_open", { which: "hermes" }).catch(() => false)) return;
    await new Promise(resolve => setTimeout(resolve, 1000));
  }
  throw t("agent.startSlow");
}
/** False when Hermes was started outside SwytchDrive: then it is not ours to stop. */
export async function stopHermes() {
  let stopped;
  try { stopped = await quiet("stop_hermes"); } catch { throw t("agent.stopFailed"); }
  if (!stopped) throw t("agent.notOurs");
}
export async function restartHermes() {
  await stopHermes();
  await startHermes();
}

/** Agentic or Manual. A running Hermes is restarted so its tools match; Manual needs none. */
export async function changeMode(mode, running) {
  setMode(mode);
  if (!running) return;
  await stopHermes();
  if (mode === "agentic") await startHermes();
}

/** App launch: the app stops the Hermes it started when it closes, so Agentic chat would find
 * nobody listening after a restart. Start it again when it is set up. Never waits, never asks. */
export async function autoStartHermes() {
  if (S.assistant !== "hermes" || !chatOn()) return;
  try {
    if (canStart(await quiet("hermes_status"))) await quiet("start_hermes", { agentic: true });
  } catch { /* the chat shows "Hermes isn't running" with a Start button */ }
}

// Without a browser here, ChatGPT signs in with a code: open its page on any device and type the code.
let code = null;
listen("hermes-device-code", ({ payload }) => {
  code = payload;
  document.querySelectorAll(".devicecode").forEach(paintCode);
});
function paintCode(box) {
  box.hidden = !code;
  if (code) box.replaceChildren(el("p", {}, t(code.opened ? "agent.codePageOpened" : "agent.codePage", { page: code.page })), el("p", { className: "lead" }, el("code", {}, code.code)), el("small", {}, t("agent.codeOnly")));
}
export function codeBox() {
  const box = el("div", { className: "devicecode", role: "status" });
  paintCode(box);
  return box;
}
export async function signInChatGPT() {
  try { await quiet("hermes_sign_in"); } catch { throw t("agent.chatgptFailed"); } finally { code = null; }
}

export async function installAgent(which) {
  try { await quiet("assistant_install", { which }); } catch { throw t("agent.installFailed"); }
}

const secret = label => el("input", { type: "password", autocomplete: "off", spellcheck: false, ariaLabel: label });
/** Paste a Gemini key. It goes to the keychain and to Hermes only. */
export function askGeminiKey(done) {
  const key = secret(t("agent.gemini"));
  confirm({ title: t("agent.geminiTitle"), text: [t("agent.geminiText"), key], note: t("setup.keySaved"), yes: t("agent.saveKey"), run: async () => {
    if (!key.value.trim()) throw t("storage.keysEmpty");
    try { await quiet("save_gemini_key", { key: key.value }); } catch { throw t("agent.geminiBad"); } finally { key.value = ""; }
    await done();
  } });
  key.focus();
}
/** The key an agent's own program asks for. */
export function askAgentKey(which, done) {
  const key = secret(t("agent.key"));
  confirm({ title: t("agent.keyTitle", { name: AGENTS[which] }), text: [t("agent.keyText"), key], note: t("setup.keySaved"), yes: t("agent.saveKey"), run: async () => {
    if (!key.value.trim()) throw t("storage.keysEmpty");
    try { await quiet("save_agent_key", { which, key: key.value }); } finally { key.value = ""; }
    await done();
  } });
  key.focus();
}

/** Setup's last step for an agent that is not ready yet: is it installed, and what it thinks with. */
export function connectAgent(which) {
  const name = AGENTS[which], view = el("div", { className: "field" }), out = el("p", { role: "status", className: "small" });
  const key = secret(t("agent.key"));
  const step = (label, run, opts) => button(label, ev => busy(ev.currentTarget, async () => {
    out.textContent = "";
    try { await run(); await refresh(); out.textContent = ""; } catch (e) { showProblem(out, e); }
  }), opts);
  const install = () => step(t("agent.install", { name }), () => { out.textContent = t("agent.installing"); return installAgent(which); });
  const refresh = async () => {
    const h = which === "hermes" ? await quiet("hermes_status").catch(() => null) : { installed: (await quiet("assistant_cli", { which }).catch(() => [false]))[0] };
    if (!h) { view.replaceChildren(el("p", {}, t("agent.unknown", { name }))); return; }
    const found = el("div", { className: "row" }, chip(h.installed ? "ok" : "quiet", t(h.installed ? "agent.found" : "agent.missing", { name })), h.installed ? null : install());
    if (which === "openclaw") view.replaceChildren(found, el("label", { className: "field" }, el("span", {}, t("agent.key")), key, el("small", {}, t("setup.keySaved"))));
    else view.replaceChildren(...[found, h.gemini || h.signed_in ? chip("ok", modelName(h)) : null,
      h.installed && !(h.gemini || h.signed_in) ? step(t("agent.chatgptSignIn"), () => { out.textContent = t("agent.chatgptOpen"); return signInChatGPT(); }) : null, codeBox(),
      h.installed && !h.gemini ? button(t("agent.geminiUse"), () => askGeminiKey(refresh), { flat: true }) : null].filter(Boolean));
  };
  refresh();
  return { view: el("div", { className: "field" }, view, out), save: async () => {
    if (which === "openclaw" && key.value.trim()) await quiet("save_agent_key", { which, key: key.value });
    key.value = "";
  } };
}
export const modelName = h => t(h?.gemini ? "agent.modelGemini" : h?.signed_in ? "agent.modelChatgpt" : "agent.modelNone");

/** What the agent's model sees, in one line. Shown in Setup and Settings (SE-7). */
export const seesLine = () => t(S.privateNames ? "agent.seesPrivate" : "agent.seesNames");

/** Hide file names from the agent. Saved in the app's settings; its next tool call follows it. */
export async function hideNames(on) {
  const s = await quiet("save_private_names", { on });
  S.privateNames = !!s.private_names;
}
