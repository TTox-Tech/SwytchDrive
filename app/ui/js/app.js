// SwytchDrive desktop shell: menu, step links, keyboard, first-run gate. Screens live in their own files.
import { $, $$, el, quiet, say, dialog, setFrame } from "./ui.js";
import { S, setMode } from "./state.js";
import setup from "./screens/setup.js";
import accounts, { account } from "./screens/accounts.js";
import pairs from "./screens/pairs.js";
import { rules, policy, history as changes } from "./screens/policies.js";
import { rule, tryRules } from "./screens/rule.js";
import inventory from "./screens/inventory.js";
import plan from "./screens/plan.js";
import people from "./screens/people.js";
import move, { resumeMove } from "./screens/move.js";
import verify from "./screens/verify.js";
import connect from "./screens/connect.js";
import cleanup from "./screens/cleanup.js";
import { moves, calls, files } from "./screens/activity.js";
import settings from "./screens/settings.js";
import mail from "./screens/mail.js";
import consoleScreen from "./screens/console.js";
import { welcome } from "./fresh.js";
import { newChat } from "./screens/assistant.js";
import { chatOn, autoStartHermes } from "./gateway.js";
import { usageMeter } from "./usage.js";
import { loadCodes, problem } from "./problem.js";
import { t, applyStrings } from "./strings.js";

const SCREENS = { console: consoleScreen, setup, welcome, connect, inventory, plan, people, move, verify, cleanup, mail, accounts, account, pairs,
  rules, rule, try: tryRules, policy, history: changes, moves, calls, files, settings };
// Five places. A place with several screens lists them under its title: steps on Console, tabs elsewhere.
const STEPS = ["connect", "inventory", "plan", "move", "verify"];
const PLACES = {
  console: ["console", ...STEPS],
  accounts: ["accounts", "pairs"],
  policies: ["rules", "policy", "history"],
  activity: ["moves", "calls", "files"],
  settings: ["settings"],
};
// Screens that belong to another one: Gmail is part of a Google source, one rule part of the rules.
const PARENT = { mail: "connect", people: "plan", cleanup: "verify", account: "accounts", rule: "rules", try: "rules" };
const placeOf = name => Object.keys(PLACES).find(p => PLACES[p].includes(PARENT[name] ?? name));
let current = null;

// Pages that come before the app: no menu, no shortcuts.
const GATES = ["setup", "welcome"];

let step = null;  // the step Manual was last on

export async function go(name, opts = {}) {
  // Manual has no chat: Console is the move page, on the step it was left at.
  if (name === "console" && !chatOn()) name = S.running ? "move" : step ?? "connect";
  if (STEPS.includes(name)) step = name;
  const screen = SCREENS[name];
  if (!screen) return;
  current = name;
  // The screen lives in the address, so a reload (F5, Ctrl+R) comes back here instead of guessing.
  const route = `#/${name}`;
  if (location.hash !== route) history.replaceState(null, "", route);
  $("#app").classList.toggle("gate", GATES.includes(name));
  const place = placeOf(name);
  $$("#nav button").forEach(b => (b.dataset.place === place ? b.setAttribute("aria-current", "page") : b.removeAttribute("aria-current")));
  // Each render gets its own box. If another go() starts before this one finishes, this box is
  // already detached, so a slow render can't add a second copy of a screen.
  const main = $("#main"), box = el("div", { className: "screen" });
  main.replaceChildren(box);
  await screen.render(box, opts);
  if (!box.isConnected) return;
  refreshChrome();
  document.title = `${$("#screen-title")?.textContent ?? "SwytchDrive"} · SwytchDrive`;
  if (opts.focus !== false) main.focus({ preventScroll: true });
}
export const currentScreen = () => current;

/** Agentic or Manual. Missing without an assistant: then there is only Manual. */
function viewSwitch() {
  if (!{ hermes: 1, openclaw: 1 }[S.assistant]) return null;
  return el("div", { className: "seg", id: "view-switch", role: "group", ariaLabel: t("shell.view") }, ["agentic", "manual"].map(v =>
    el("button", { type: "button", ariaPressed: String(S.view === v), title: t(`view.${v}Title`), onclick: () => {
      if (S.view === v) return;
      setMode(v);
      // The chat lives on Console, so Agentic opens it from any step.
      if (v === "agentic" && current !== "console") go("console");
    } }, t(`view.${v}`))));
}

/** Links to the screens of a place, the open one underlined. */
function links(names, id, label) {
  const lit = PARENT[current] ?? current;
  return el("nav", { className: "links", id, ariaLabel: label }, names.map(name =>
    el("button", { type: "button", "data-go": name, ariaCurrent: name === lit ? "page" : null }, t(`nav.${name}`), name === "move" ? held() : null)));
}
const held = () => el("span", { className: "count", title: t("shell.held") }, S.approvalsWaiting ? String(S.approvalsWaiting) : "");

setFrame(() => {
  const place = placeOf(current), screens = PLACES[place] ?? [];
  // In Agentic the chat runs the steps, so Console itself shows no links.
  // The chat has the usage indicator next to its message box, every other step in its title row.
  if (place === "console") return current === "console" && chatOn() ? { end: viewSwitch(), under: null }
    : { end: [usageMeter(), viewSwitch()], under: links(STEPS, "steps", t("shell.steps")) };
  // A page under another one, such as a single rule, has its own title and no tabs.
  if (screens.length < 2 || !screens.includes(current)) return {};
  return { place: t(`place.${place}`), end: current === "calls" ? usageMeter({ log: false }) : null, under: links(screens, "tabs", t("shell.sections")) };
});

/** Counts on the menu and the tabs. Called after anything changes the job. */
export function refreshChrome() {
  $$(".count").forEach(c => c.replaceWith(held()));
}

function buildChrome() {
  applyStrings();
  $("#nav").append(...Object.keys(PLACES).map((place, i) => {
    const label = t(`place.${place}`);
    return el("button", { type: "button", "data-place": place, title: t("nav.withKey", { label, key: i + 1 }) }, label, place === "console" ? held() : null);
  }));
  window.addEventListener("assistant-change", () => {
    if (current === "console") return go("console", { focus: false });
    const box = $("#view-switch"), next = viewSwitch();
    if (box && next) box.replaceWith(next); else box?.remove();
  });
  document.addEventListener("click", ev => {
    const b = ev.target.closest("[data-go], [data-place]");
    if (b && !$("#app").classList.contains("gate")) go(b.dataset.go ?? PLACES[b.dataset.place][0], { tab: b.dataset.tab });
  });
}

// Listed under Settings › This computer and behind "?". Approve and Start never have a key.
const SHORTCUTS = [["Alt+1 … Alt+4", "places"], ["Alt+5", "settings"], ["Ctrl+N", "newChat"], ["Alt+P", "pause"], ["Alt+R", "retry"], ["Escape", "escape"], ["?", "list"]].map(([k, v]) => [k, t(`shortcuts.${v}`)]);
export function showShortcuts() {
  dialog({ title: t("shortcuts.title"), body: [el("div", { className: "shortcuts" }, ...SHORTCUTS.flatMap(([k, v]) => [el("kbd", {}, k), el("span", {}, v)])), el("p", { className: "quiet small" }, t("shortcuts.never"))] });
}

document.addEventListener("keydown", ev => {
  if ($("#app").classList.contains("gate")) return;
  const typing = ev.target.closest("input, textarea, select");
  if (ev.altKey && !ev.ctrlKey && !ev.metaKey) {
    const k = ev.key.toLowerCase();
    if (/^[1-5]$/.test(k)) { ev.preventDefault(); go(Object.values(PLACES)[k - 1][0]); }
    else if (k === "p" && current === "move") { ev.preventDefault(); $("#pause-resume")?.click(); }
    else if (k === "r" && current === "move") { ev.preventDefault(); $("#retry-failed")?.click(); }
    return;
  }
  if ((ev.ctrlKey || ev.metaKey) && !ev.shiftKey && ev.key.toLowerCase() === "n" && chatOn()) {
    ev.preventDefault();
    newChat();
    return go("console").then(() => $("#main textarea")?.focus());
  }
  if (ev.key === "?" && !typing && !$("dialog[open]")) { ev.preventDefault(); showShortcuts(); }
});

async function start() {
  buildChrome();
  loadCodes();
  // Read before anything navigates: go() rewrites the address.
  const routed = location.hash.replace(/^#\//, "").split("/")[0];
  S.doctor = await quiet("doctor").catch(() => ({ cli: null, token: false }));
  if (!S.doctor.cli || S.doctor.locked || !S.doctor.configured || !(S.doctor.token || S.doctor.environment || S.doctor.session)
    || (S.doctor.token && S.doctor.session)) return go("setup");
  try {
    S.job = await quiet("job_view", { filter: "all", query: "", offset: 0, limit: 1 });
    refreshChrome();
  } catch { /* no rules or no job yet */ }
  // A reload keeps the scan this app session already made.
  try {
    const scan = await quiet("scan_saved");
    if (scan && !S.scan) { S.scan = scan; scan.top.forEach(x => S.nodes.set(x.id, x)); refreshChrome(); }
  } catch { /* nothing scanned yet */ }
  // Hermes is stopped when the app closes, so start it again for Agentic chat.
  autoStartHermes();
  // Only a copy that really began and stopped part way opens on Move. A drafted plan that
  // nobody started is not "unfinished" (F-94). A reload returns to the screen it was on.
  const resumable = !!S.job?.resumable;
  // Manual starts at Connect (the wizard needs connected accounts); Agentic at the chat.
  const home = chatOn() ? "console" : "connect";
  const back = Object.hasOwn(SCREENS, routed) && !GATES.includes(routed) ? routed : null;
  const open = () => go(back ?? (resumable ? "move" : home));
  // The person chose this restart, so a move it paused goes on without another question.
  const paused = resumable ? await quiet("update_continues").catch(() => null) : null;
  if (paused) {
    try { sessionStorage.setItem("fresh-asked", "1"); } catch { /* asked again after a reload */ }
    try { await resumeMove(); } catch { /* the Move page says why and offers Resume */ }
    return go("move");
  }
  if (!await welcomeBack(open)) await open();
}

// A new app session that finds Google accounts still connected asks once: keep them or start
// fresh. Asked once per app start (sessionStorage survives a reload, not a restart).
async function welcomeBack(open) {
  try { if (sessionStorage.getItem("fresh-asked")) return false; } catch { return false; }
  const got = await quiet("accounts").catch(() => null);
  if (!got?.source && !got?.dest) return false;
  S.accounts = got;
  const answered = next => { try { sessionStorage.setItem("fresh-asked", "1"); } catch { /* asked again after a reload */ } next(); };
  await go("welcome", {
    onKeep: () => answered(open),
    onFresh: signedOut => answered(() => go(signedOut ? "setup" : chatOn() ? "console" : "connect")),
  });
  return true;
}
window.addEventListener("unhandledrejection", e => { e.preventDefault(); if (!$("#live").textContent) say(problem(e.reason), true); });
start();
