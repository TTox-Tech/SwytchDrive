// Settings: a list of sections on the left, plain rows on the right. A row says what is set and has
// the buttons that change it. Accounts, storage and policies have their own places in the menu.
import { el, button, chip, quiet, busy, head, line, lines, table, toggle, dialog, confirm, say, activity, n, connectionProblem } from "../ui.js";
import { S, setAssistant } from "../state.js";
import { AGENTS, agenticMode, askAgentKey, askGeminiKey, canStart, changeMode, codeBox, hideNames, installAgent, modelName, restartHermes, seesLine, signInChatGPT, startHermes, stopHermes } from "../gateway.js";
import { allowGoogle } from "../addaccount.js";
import { offerFreshStart } from "../fresh.js";
import { chooseWorkspace } from "../workspace.js";
import { askToNotify } from "../notify.js";
import { setupProblem } from "./setup.js";
import { go, showShortcuts } from "../app.js";
import { readUsage, usageOf, usageNote } from "../usage.js";
import { fixText, loadCodes, reason, showProblem, withCode } from "../problem.js";
import { t } from "../strings.js";

const SECTIONS = ["swytchcode", "agent", "approvals", "data", "device", "advanced"];
// Older links still open the right section.
const ALIAS = { connections: "swytchcode", account: "swytchcode", assistant: "agent", local: "data" };
let section = "swytchcode", sub = null;  // sub: a page under a section

const again = () => go("settings", { focus: false });
const open = (name, page = null) => { section = name; sub = page; again(); };
/** Run an action behind a button. Its error stays on the page, above the rows. */
const act = (out, label, run, opts = {}) => button(label, ev => busy(ev.currentTarget, async () => {
  out.textContent = "";
  try { await run(); } catch (e) { showProblem(out, e); }
}), opts);
const guard = () => { if (S.running) throw t("settings.moveFirst"); };
const text = (key, props = {}) => el("input", { type: "text", autocomplete: "off", spellcheck: false, ariaLabel: t(key), ...props });

export default {
  async render(main, opts = {}) {
    if (opts.tab) { section = ALIAS[opts.tab] ?? (SECTIONS.includes(opts.tab) ? opts.tab : section); sub = null; }
    else if (opts.focus !== false) sub = null;
    const list = el("nav", { className: "setnav", ariaLabel: t("settings.sections") }, ...SECTIONS.map(id =>
      el("button", { type: "button", className: "flat", ariaCurrent: id === section ? "page" : null, onclick: () => open(id) }, t(`settings.${id}`))));
    const out = el("p", { role: "status", className: "small bad" });
    const body = el("section", { className: "setbody", ariaLabelledby: "set-title" }, el("h2", { id: "set-title" }, t(sub ? `settings.${sub}` : `settings.${section}`)),
      sub ? el("div", {}, el("button", { type: "button", className: "link quiet", onclick: () => open(section) }, t("settings.back", { name: t(`settings.${section}`) }))) : null, out);
    main.append(head(t("place.settings")), el("div", { className: "settings" }, list, body));
    const view = await (sub === "setup" ? agentSetup(out) : sub === "log" ? appLog(out) : sub === "codes" ? errorCodes() : PAGES[section](out));
    if (body.isConnected) body.append(...[].concat(view));
    if (sub === "log") body.querySelector("#activity").onactivity();
  },
};

const PAGES = { swytchcode, agent, approvals, data, device, advanced };

async function swytchcode(out) {
  const [d, info, spent] = await Promise.all([quiet("doctor").catch(() => S.doctor ?? {}), quiet("settings_info").catch(() => null), readUsage()]);
  S.doctor = d;
  const signOut = () => confirm({ title: t("setup.outTitle"), text: t("setup.outText", { who: d.session ?? t("setup.thisAccount") }), yes: t("setup.out"), run: async () => {
    guard();
    await quiet("swytchcode_logout");
    S.doctor = await quiet("doctor").catch(() => ({ ...d, session: null }));
    go(S.doctor.session || S.doctor.token || S.doctor.environment ? "settings" : "setup");
  } });
  const addKey = () => {
    const key = text("setup.key", { type: "password", id: "sc-key" });
    confirm({ title: t("setup.keyTitle"), text: [t("setup.keyText"), key, d.session ? el("p", { className: "small" }, t("settings.keyReplaces", { who: d.session })) : null], note: t("setup.keySaved"), yes: t("agent.saveKey"), run: async () => {
      const token = key.value.trim();
      if (!token) throw t("setup.keyEmpty");
      guard();
      key.value = "";
      try { await quiet("setup", { token, workspaceName: null }); } catch (e) { throw String(e).startsWith("Policy pack differs.") ? t("settings.packDiffers") : setupProblem(e); }
      again();
    } });
    key.focus();
  };
  const forgetKey = () => confirm({ title: t("settings.keyForget"), text: t("settings.keyForgetText"), yes: t("settings.forget"), run: async () => {
    guard();
    await quiet("clear_token");
    S.doctor = await quiet("doctor").catch(() => ({ ...d, token: false }));
    go(S.doctor.session || S.doctor.environment ? "settings" : "setup");
  } });
  const fresh = async () => {
    S.accounts = await quiet("accounts").catch(() => S.accounts);
    offerFreshStart({ unfinished: !!S.job?.resumable, onDone: signedOut => go(signedOut ? "setup" : "accounts") });
  };
  return lines(
    line(t("connect.account"), d.token || d.environment ? t("settings.withKey") : d.session ?? t("settings.signedOut"),
      // swy uses a key before the browser sign-in, so the line names what is really in use.
      !d.session ? null : d.token ? t("settings.keyWins", { who: d.session }) : d.environment ? null : t("settings.withBrowser"),
      d.session && d.token ? button(t("settings.chooseSignIn"), () => go("setup"), { disabled: S.running })
        : d.session ? button(t("setup.out"), signOut, { disabled: S.running })
        : d.environment ? null : button(t("setup.browser"), () => go("setup", { browser: d.token }), { disabled: S.running })),
    line(t("setup.key"), t(d.token ? "accounts.keysSaved" : d.environment ? "settings.keyEnv" : "settings.keyNone"), t("settings.keyNote"),
      button(t(d.token ? "settings.replace" : "settings.add"), addKey, { disabled: S.running }), d.token ? button(t("settings.forget"), forgetKey, { disabled: S.running }) : null),
    line(t("settings.workspace"), d.workspace || t("settings.workspaceDefault"), t("settings.workspaceHint"), button(t("settings.change"), ev => busy(ev.currentTarget, async () => {
      out.textContent = "";
      try { await chooseWorkspace(again); } catch (e) { out.textContent = connectionProblem(e); }
    }), { disabled: S.running })),
    line(t("settings.usage"), spent ? usageOf(spent) : t("settings.unknown"), spent ? usageNote(spent) : null),
    line(t("settings.google"), t("settings.googleText"), t("settings.googleNote"), button(t("connect.gmailOpen"), allowGoogle, { disabled: !d.configured })),
    line(t("settings.folder"), el("code", {}, info?.project ?? t("settings.unknown")), t("settings.folderNote")),
    line(t("fresh.start"), t("settings.freshText"), null, button(t("fresh.start"), ev => busy(ev.currentTarget, fresh), { disabled: S.running })));
}

const statusOf = async which => {
  if (which === "hermes") return quiet("hermes_status").catch(() => null);
  const [cli, running] = await Promise.all([quiet("assistant_cli", { which }).catch(() => [false]), quiet("agent_port_open", { which }).catch(() => false)]);
  return { installed: cli[0], running };
};
const runs = (h, name) => !h ? chip("quiet", t("agent.unknown", { name })) : !h.installed ? chip("quiet", t("agent.notInstalled")) : h.running ? chip("ok", t("agent.running")) : chip("quiet", t("agent.stopped"));

// The ChatGPT models this version was made for. Another one chosen with `hermes model` is listed too.
const MODELS = [["gpt-6.3-astra", t("agent.modelAstra")], ["gpt-6.1-sol", t("agent.modelSol")]];
const chatgpt = h => !!h?.signed_in && !h.gemini && !!h.model;
/** A list whose choice is saved at once. A running Hermes reads it when it starts, so restart it. */
function agentPick(label, options, value, save, h, name, out) {
  const pick = el("select", { ariaLabel: label, onchange: async () => {
    pick.disabled = true;
    out.textContent = "";
    try {
      await quiet("save_agent_model", save(pick.value));
      if (h.running) await restartHermes(); else say(t("agent.modelSaved", { name }));
    } catch (e) { out.textContent = String(e); }
    pick.disabled = false;
    if (!out.textContent) again();
  } }, ...options.map(([id, text]) => el("option", { value: id, selected: id === value }, text)));
  return pick;
}
const models = (h, name, out) => agentPick(t("agent.model"), MODELS.some(([id]) => id === h.model) ? MODELS : [[h.model, h.model], ...MODELS], h.model, model => ({ model }), h, name, out);
const depth = (h, name, out) => agentPick(t("agent.thinking"), ["low", "medium", "high", "xhigh"].map(v => [v, t(`agent.thinking.${v}`)]), h.thinking, thinking => ({ thinking }), h, name, out);

async function agent(out) {
  const which = S.assistant, name = AGENTS[which], setup = button(t("settings.setup"), () => open("agent", "setup"));
  if (!name) return lines(line(t("setup.agent"), t("agent.none"), t("agent.noneNote"), button(t("agent.choose"), () => open("agent", "setup"))));
  const h = await statusOf(which);
  const sees = el("small", { id: "agent-sees" }, seesLine());
  const mode = el("select", { ariaLabel: t("agent.mode"), onchange: async () => {
    const from = S.view;
    out.textContent = "";
    mode.disabled = true;
    try { await changeMode(mode.value, which === "hermes" && h?.running); } catch (e) { showProblem(out, e); }
    mode.disabled = false;
    if (from !== S.view && !out.textContent) again();
  } }, ...["agentic", "manual"].map(v => el("option", { value: v, selected: v === (agenticMode() ? "agentic" : "manual") }, t(`agent.mode.${v}`))));
  const own = which === "hermes";
  return lines(
    line(t("setup.agent"), name, runs(h, name), own && h?.running ? act(out, t("agent.restart"), async () => { await restartHermes(); again(); }) : null,
      own && canStart(h) && agenticMode() ? act(out, t("agent.start"), async () => { await startHermes(); again(); }) : null, setup),
    own ? line(t("agent.model"), chatgpt(h) ? models(h, name, out) : modelName(h), t(chatgpt(h) ? "agent.modelPlan" : "agent.modelNote"), button(t(h?.gemini ? "settings.change" : "agent.addGemini"), () => h?.gemini ? open("agent", "setup") : askGeminiKey(again))) : null,
    own && h?.model ? line(t("agent.thinking"), depth(h, name, out), t("agent.thinkingNote")) : null,
    line(t("agent.mode"), mode),
    line(t("agent.names"), t("agent.hide"), sees, toggle(t("agent.hide"), S.privateNames, async on => {
      try { await hideNames(on); } catch (e) { out.textContent = t("agent.hideFailed"); throw e; }
      sees.textContent = seesLine();
    })),
    line(t("agent.can"), t(own ? "agent.canText" : "agent.canLess"), t("agent.cannot")));
}

/** Everything about the agent's own program: choose it, start it, its model, its key and its limits. */
async function agentSetup(out) {
  const which = S.assistant, name = AGENTS[which];
  const pick = el("select", { ariaLabel: t("setup.agent"), onchange: () => { setAssistant(pick.value); again(); } }, ...["none", ...Object.keys(AGENTS)].map(v => el("option", { value: v, selected: v === which }, AGENTS[v] ?? t("ask.none"))));
  const chosen = line(t("setup.agent"), pick, t(name ? "agent.pickNote" : "agent.noneNote"));
  if (!name) return lines(chosen);
  const own = which === "hermes";
  const [h, key] = await Promise.all([statusOf(which), quiet("agent_key_status", { which }).catch(() => null)]);
  const redo = (label, run, opts) => act(out, label, async () => { await run(); again(); }, opts);
  const forget = (title, words, command, args) => button(t("settings.forget"), () => confirm({ title, text: words, yes: t("settings.forget"), run: async () => { await quiet(command, args); again(); } }));
  // A running Hermes reads its model and key when it starts.
  const fresh = async () => { if (own && h?.running) await restartHermes(); again(); };
  const box = h?.sandbox;
  return lines(chosen,
    line(t("agent.program"), runs(h, name), own ? null : t("agent.ownProgram"), !h || h.installed ? null : redo(t("agent.install", { name }), () => installAgent(which)),
      own && h?.running ? redo(t("agent.stop"), stopHermes) : null, own && h?.installed && !h.running ? redo(t("agent.start"), startHermes, { disabled: !canStart(h) || !agenticMode() }) : null),
    own ? line(t("agent.chatgpt"), el("div", { className: "field" }, t(h?.signed_in === "hermes" ? "agent.chatgptOwn" : h?.signed_in ? "agent.chatgptOn" : "agent.chatgptOff"), codeBox()), t("agent.chatgptNote"),
      h?.installed ? redo(t(h.signed_in ? "agent.chatgptAgain" : "agent.chatgptSignIn"), signInChatGPT) : null) : null,
    own ? line(t("agent.gemini"), t(h?.gemini ? "accounts.keysSaved" : "agent.notSaved"), t("agent.geminiNote"), button(t(h?.gemini ? "settings.replace" : "settings.add"), () => askGeminiKey(fresh)),
      h?.gemini ? forget(t("agent.geminiForget"), t("agent.geminiForgetText"), "forget_gemini_key") : null) : null,
    line(t("agent.connection"), h?.running ? chip("ok", t("agent.answers")) : chip("quiet", t("agent.silent")), t("agent.testNote"),
      act(out, t("agent.test"), async () => { try { await quiet("test_agent", { which }); } catch { throw t("agent.testFailed"); } say(t("agent.testOk")); }, { disabled: !key || !h?.running })),
    line(t("agent.key"), t(key ? "accounts.keysSaved" : "agent.notSaved"), t(own ? "agent.keyOwn" : "agent.keyText"), button(t(key ? "settings.replace" : "settings.add"), () => askAgentKey(which, again)),
      key ? forget(t("agent.keyForget", { name }), t("agent.keyForgetText"), "forget_agent_key", { which }) : null),
    own && h?.running ? line(t("agent.limits"), box?.state === "sandboxed" ? chip("ok", t("agent.limitsOk")) : chip("pending", t("agent.limitsOpen", { why: box?.why ?? t("agent.notStartedHere") })), t("agent.limitsNote")) : null);
}

const PHONE = "swytchdrive approvals telegram";
async function approvals() {
  const info = await quiet("settings_info").catch(() => null);
  const phone = () => { const d = dialog({ title: t("approvals.phoneTitle"), body: [el("p", {}, t("approvals.phoneSteps")), el("pre", { className: "cmd" }, PHONE), el("p", { className: "quiet small" }, t("approvals.phoneNote"))],
    actions: [button(t("scan.close"), () => d.close()), button(t("specPlan.copyCmd"), async () => { try { await navigator.clipboard.writeText(PHONE); say(t("specPlan.copied")); } catch { say(t("approvals.copyByHand"), true); } })] }); };
  const state = "Notification" in window ? Notification.permission : "denied";
  return lines(
    line(t("approvals.here"), t("approvals.always"), t("approvals.alwaysNote")),
    line(t("approvals.phone"), t(info?.telegram ? "approvals.on" : "approvals.off"), t("approvals.phoneText"), button(t(info?.telegram ? "settings.change" : "connect.gmailOpen"), phone)),
    line(t("approvals.notify"), t(`approvals.notify.${state}`), t("approvals.notifyNote"), state === "default" ? button(t("approvals.allow"), async () => { await askToNotify(); again(); }) : null));
}

async function data() {
  const [info, id] = await Promise.all([quiet("settings_info").catch(() => null), quiet("data_key").catch(() => null)]);
  const rotate = () => confirm({ title: t("data.newKey"), text: t("data.newKeyText"), note: t("data.newKeyNote"), yes: t("data.newKeyYes"), run: async () => {
    guard();
    const r = await quiet("rotate_data_key");
    say(t("data.newKeyDone", { n: n(r.rewritten) }));
    again();
  } });
  return lines(
    line(t("data.records"), t("data.recordsText"), el("code", {}, info?.data_dir ?? t("settings.unknown"))),
    line(t("data.encryption"), t("data.encryptionText"), el("span", {}, t("data.keyId"), " ", el("code", { id: "data-key" }, id ?? t("settings.unknown"))), button(t("data.newKeyYes"), rotate, { disabled: S.running || !id })),
    line(t("data.files"), t("data.filesText"), t("data.filesNote")),
    line(t("data.secrets"), t("data.secretsText"), t("data.secretsNote")));
}

/** Look for a newer version. It is installed only from the dialog. */
async function checkUpdates(out) {
  out.textContent = "";
  let found;
  try { found = await quiet("update_check"); } catch { out.textContent = t("update.failed"); return; }
  if (!found) { out.textContent = t("update.none"); return; }
  confirm({
    title: t("update.ready", { v: found.version }), yes: t("update.install"), no: t("update.later"),
    text: found.notes.length ? el("ul", {}, ...found.notes.map(x => el("li", {}, x))) : [], note: t("update.how"),
    run: async state => {
      state.textContent = "";
      say(t("update.loading"));
      try { await quiet("update_install", { drive: !!S.running }); }
      catch (e) { throw withCode(t(reason(e).includes("not paused yet") ? "update.notPaused" : "update.notInstalled"), e); }
    },
  });
}

async function device() {
  const [d, info, updates] = await Promise.all([quiet("doctor").catch(() => S.doctor ?? {}), quiet("settings_info").catch(() => null), quiet("updates_offered").catch(() => false)]);
  const found = el("span", { role: "status" });
  S.doctor = d;
  return lines(
    line(t("device.version"), t("device.versionText", { v: info?.version ?? "" }), el("span", {}, d.runtime ?? "", el("br"), el("code", {}, d.cli || t("device.noCli")), updates ? el("br") : "", found), updates ? button(t("update.check"), ev => busy(ev.currentTarget, () => checkUpdates(found))) : ""),
    line(t("device.signIn"), t(d.demo ? d.relay ? "device.signInRelay" : "device.signInLink" : "device.signInHere"), d.demo && !d.relay ? t("device.signInLinkNote") : null),
    line(t("device.motion"), t("device.motionText")),
    line(t("device.keyboard"), t("shortcuts.title"), null, button(t("device.view"), showShortcuts)),
    line(t("device.diagnostics"), t("device.diagnosticsText"), t("device.diagnosticsNote"), button(t("device.view"), () => open("device", "log"))),
    line(t("settings.codes"), t("device.codesText"), t("device.codesNote"), button(t("device.view"), () => open("device", "codes"))));
}

/** Every error code with its title and fix: the list `swytchdrive errors` prints. */
async function errorCodes() {
  const codes = await loadCodes();
  const find = el("input", { type: "search", autocomplete: "off", spellcheck: false, ariaLabel: t("codes.find"), placeholder: t("codes.find") });
  const list = el("div", { className: "plain", role: "status" });
  const paint = () => {
    const want = find.value.trim().toLowerCase(), hits = codes.filter(c => `${c.code} ${c.title} ${c.fix}`.toLowerCase().includes(want));
    list.replaceChildren(hits.length ? table([t("codes.code"), t("codes.what"), t("codes.fix")], hits.map(c => [el("code", {}, c.code), c.title, { note: el("span", {}, ...fixText(c.fix)) }]), t("settings.codes")) : el("p", { className: "empty quiet" }, t("codes.none")));
  };
  find.oninput = paint;
  paint();
  return [find, list];
}

/** What the window asked the app to do since it opened. Operation names and counts only. */
function appLog(out) {
  const stream = el("div", { id: "activity", role: "log", ariaLabel: t("settings.log"), tabIndex: 0 });
  stream.onactivity = () => stream.replaceChildren(...activity.slice().reverse().map(([time, operation, outcome]) =>
    el("div", {}, el("time", {}, time), el("span", {}, operation), el("span", { className: outcome === "Failed" ? "bad" : "quiet" }, outcome))));
  return [el("div", { className: "sectionhead" }, el("p", { className: "quiet small" }, t("device.logText")), act(out, t("device.export"), async () => {
    try { const r = await quiet("export_diagnostics"); say(t("device.exported", { path: r.path })); } catch { throw t("export.failed"); }
  })), stream];
}

const COMMANDS = [["swy whoami", "access"], ["swy policy validate", "policy"], ["swytchdrive status source", "from"], ["swytchdrive status dest", "to"], ["swytchdrive scan", "count"]];
let answer = null, running = false;  // the last command's answer stays while you look around
function advanced() {
  const shown = el("div", { role: "log", ariaLabel: t("advanced.output"), id: "command-output" });
  const paint = () => shown.replaceChildren(...(answer ? [el("h3", {}, t("advanced.output")), el("pre", { className: "cmd" }, answer)] : []));
  const run = command => button(t("advanced.run"), ev => busy(ev.currentTarget, async () => {
    if (running) return;
    running = true;
    answer = `${command}\n${t("advanced.running")}`;
    paint();
    let got;
    try { got = await quiet("console", { input: command }); } catch (e) { got = withCode(t(reason(e).startsWith("Another task is running") ? "advanced.busy" : "advanced.failed"), e); }
    running = false;
    answer = `${command}\n${got}`;
    if (shown.isConnected) paint(); else if (document.querySelector("#command-output")) again();
  }));
  paint();
  return [el("p", { className: "quiet small" }, t("advanced.text")),
    el("div", { className: "plain" }, table([t("advanced.command"), t("advanced.does"), ""], COMMANDS.map(([command, id]) => [t(`advanced.${id}`), el("code", {}, command), run(command)]), t("settings.advanced"))), shown];
}
