// SwytchDrive desktop shell: rail, top bar, keyboard, first-run gate. Screens live in their own files.
import { $, $$, el, icon, quiet, say, dialog } from "./ui.js";
import { S } from "./state.js";
import { studio, security, rehearsal } from "./screens/studio.js";
import power from "./screens/power.js";
import setup from "./screens/setup.js";
import accounts from "./screens/accounts.js";
import inventory from "./screens/inventory.js";
import plan from "./screens/plan.js";
import move from "./screens/move.js";
import verify from "./screens/verify.js";
import approvals from "./screens/approvals.js";
import audit from "./screens/audit.js";
import settings from "./screens/settings.js";
import mail from "./screens/mail.js";
import consoleScreen from "./screens/console.js";
import { openAssistant, syncAssistant } from "./screens/assistant.js";
import { offerFreshStart } from "./fresh.js";
import { chatOn, autoStartHermes } from "./gateway.js";

const SCREENS = { console: consoleScreen, studio, security, rehearsal, power, setup, accounts, inventory, plan, move, verify, approvals, log: audit, settings, mail };
const NAV = [
  ["Migration", [["console", "Console", "cube"], ["accounts", "Connect", "accounts"], ["inventory", "Scan", "inventory"], ["plan", "Plan", "plan"], ["move", "Move", "move"], ["verify", "Verify", "verify"]]],
  ["Governance", [["approvals", "Approvals", "approvals"], ["log", "Audit log", "log"], ["studio", "Policy Studio", "studio"], ["security", "Security Center", "shield"], ["power", "Power Play", "power"]]],
];
const ORDER = ["accounts", "inventory", "plan", "move", "verify", "approvals", "log", "settings"];
// Screens without a rail entry light up the step they belong to. Gmail is part of a Google source.
const PARENT = { mail: "inventory" };
let current = null;

export async function go(name, opts = {}) {
  // Manual means no chat anywhere: Console is the chat, so it falls back to Connect.
  if (name === "console" && !chatOn()) name = "accounts";
  const screen = SCREENS[name];
  if (!screen) return;
  current = name;
  // The screen lives in the address, so a reload (F5, Ctrl+R) comes back here instead of guessing.
  const route = `#/${name}`;
  if (location.hash !== route) history.replaceState(null, "", route);
  syncAssistant(name === "setup", name === "console");
  $("#app").classList.toggle("gate", name === "setup");
  const lit = PARENT[name] ?? name;
  $$("[data-go]").forEach(b => (b.dataset.go === lit ? b.setAttribute("aria-current", "page") : b.removeAttribute("aria-current")));
  // Each render gets its own box. If another go() starts before this one finishes, this box is
  // already detached, so a slow render can't add a second copy of a screen.
  const main = $("#main"), box = el("div", { className: "screen" });
  main.replaceChildren(box);
  $("#hint").textContent = screen.hint ?? "";
  await screen.render(box, opts);
  if (!box.isConnected) return;
  refreshChrome();
  document.title = `${$("#screen-title")?.textContent ?? "SwytchDrive"} · SwytchDrive`;
  if (opts.focus !== false) main.focus({ preventScroll: true });
}
export const currentScreen = () => current;

/** Rail counters and the job id in the top bar. Called after anything changes the job. */
export function refreshChrome() {
  $("#job-id").textContent = S.job?.id ? `SD-${S.job.id.slice(0, 6).toUpperCase()}` : "No plan yet";
  const c = $("#approvals-count");
  c.textContent = S.approvalsWaiting ? String(S.approvalsWaiting) : "";
  c.title = S.approvalsWaiting ? "Items held for approval" : "";
  // Connect, Scan, Plan, Move, Verify: the rail and the pills use the same words. done steps get a check, the first open one is current.
  const p = S.job?.progress;
  const copied = !!p?.total && p.done >= p.total;
  const done = [!!(S.accounts.source && S.accounts.dest), !!S.scan || !!S.job, !!(S.plan || S.job), copied, false];
  const now = done.indexOf(false);
  $("#steps").replaceChildren(...[["accounts", "Connect"], ["inventory", "Scan"], ["plan", "Plan"], ["move", "Move"], ["verify", "Verify"]].map(([to, label], i) =>
    el("li", {}, el("button", { type: "button", className: "flat", onclick: () => go(to), ariaCurrent: i === now ? "step" : null, title: `${label} · ${done[i] ? "done" : i === now ? "next" : "later"}` },
      done[i] ? icon("check", 14) : el("span", { className: "dot", ariaHidden: "true" }), label))));
}

function buildChrome() {
  const nav = $("#nav");
  const toggle = $("#toggle-nav");
  toggle.append(icon("rail"));
  const narrow = matchMedia("(max-width: 960px)");
  const syncRail = () => {
    const compact = localStorage.getItem("rail") === "compact" || narrow.matches;
    $("#app").classList.toggle("compact", compact);
    toggle.hidden = narrow.matches;
    toggle.setAttribute("aria-expanded", String(!compact));
  };
  toggle.onclick = () => {
    localStorage.setItem("rail", $("#app").classList.contains("compact") ? "full" : "compact");
    syncRail();
  };
  narrow.onchange = syncRail;
  syncRail();
  for (const [section, items] of NAV) {
    nav.append(el("div", { className: "sect" }, section));
    for (const [id, label, ico] of items) {
      const key = ORDER.indexOf(id) + 1;
      const b = el("button", { type: "button", "data-go": id, ariaLabel: label, title: key ? `${label} · Alt+${key}` : label }, icon(ico, 19), el("span", { className: "navcap" }, label));
      b.append(id === "approvals" ? el("span", { className: "count", id: "approvals-count" }) : el("span", { className: "navnum" }, key ? String(key).padStart(2, "0") : ""));
      nav.append(b);
    }
  }
  $("#nav-settings").append(icon("settings"), el("span", { className: "navcap" }, "Settings & policies"));
  $("#session-state").append(icon("check", 15), "Local session");
  $("#rules-locked").append(icon("lock", 16), el("span", { className: "long" }, "Policy pack"));
  const syncChat = () => { $('[data-go="console"]').hidden = !chatOn(); };
  syncChat();
  window.addEventListener("assistant-change", () => { syncChat(); current === "console" ? go("console", { focus: false }) : syncAssistant(current === "setup"); });
  $("#open-help").append(icon("keys"));
  document.addEventListener("click", ev => {
    const b = ev.target.closest("[data-go]");
    if (b && !$("#app").classList.contains("gate")) go(b.dataset.go, { tab: b.dataset.tab });
  });
  $("#open-assistant").onclick = () => openAssistant();
  $("#open-help").onclick = showShortcuts;
  $("#open-jump").append(icon("right", 16), el("span", { className: "long" }, "Jump or ask…"), el("kbd", {}, "Ctrl K"));
  $("#open-jump").onclick = openPalette;
}

// Ctrl K: jump to a screen, or hand a question to the assistant. Nothing here approves or starts a move.
function openPalette() {
  if ($("#app").classList.contains("gate") || $("dialog[open]")) return;
  const name = chatOn() ? { hermes: "Hermes", openclaw: "OpenClaw" }[S.assistant] : null;
  const screens = [...NAV.flatMap(([, items]) => items.map(([id, label]) => [id, label])), ["settings", "Settings & policies"]].filter(([id]) => id !== "console" || chatOn());
  // Gmail only exists for a Google source.
  if (S.accounts.source) screens.push(["mail", "Gmail (Google source)"]);
  const d = el("dialog", { className: "palette", ariaLabel: "Command palette" });
  const input = el("input", { type: "text", placeholder: name ? `Go to a screen, or ask ${name}…` : "Go to a screen…", ariaLabel: "Jump or run", autocomplete: "off", spellcheck: false });
  const list = el("ul", { role: "listbox", ariaLabel: "Results" });
  let items = [], at = 0;
  const run = item => { d.close(); item.run(); };
  const paint = () => {
    const q = input.value.trim().toLowerCase();
    items = screens.filter(([, label]) => !q || label.toLowerCase().includes(q)).map(([id, label]) => ({ label, hint: "Go to", run: () => go(id) }));
    if (q && name) items.push({ label: `Ask ${name}: ${input.value.trim()}`, hint: "Opens Console, you press Send", run: async () => {
      const text = input.value.trim();
      await go("console");
      const ask = $("#main textarea");
      if (ask && !ask.disabled) { ask.value = text; ask.focus(); }
    } });
    at = Math.min(at, Math.max(0, items.length - 1));
    list.replaceChildren(...items.map((item, i) => el("li", { role: "option", ariaSelected: String(i === at), onclick: () => run(item), onmousemove: () => { if (at !== i) { at = i; paint(); } } },
      el("span", {}, item.label), el("small", {}, item.hint))));
    if (!items.length) list.append(el("li", { className: "quiet" }, "No match"));
  };
  input.oninput = () => { at = 0; paint(); };
  input.onkeydown = ev => {
    if (ev.key === "ArrowDown" || ev.key === "ArrowUp") { ev.preventDefault(); at = (at + (ev.key === "ArrowDown" ? 1 : -1) + items.length) % Math.max(1, items.length); paint(); }
    else if (ev.key === "Enter" && items[at]) { ev.preventDefault(); run(items[at]); }
  };
  d.addEventListener("close", () => d.remove(), { once: true });
  d.append(el("div", { className: "bar" }, icon("right", 16), input, el("kbd", {}, "Esc")), list,
    el("p", { className: "foot" }, "↑↓ move · Enter open · Approve and Start stay on their own buttons"));
  document.body.append(d);
  paint();
  d.showModal();
  input.focus();
}

function showShortcuts() {
  const rows = [["Ctrl+K", "Jump to a screen or ask the assistant"], ["Alt+0", "Console"], ["Alt+1 … Alt+8", "Connect, Scan, Plan, Move, Verify, Approvals, Audit log, Settings"], ["Alt+J", "Assistant"], ["Alt+P", "Pause or resume the move"], ["Alt+R", "Retry failed items on Move"], ["Escape", "Close a dialog or the assistant"], ["?", "This list"]];
  dialog({ title: "Keyboard shortcuts", body: [el("div", { className: "shortcuts" }, ...rows.flatMap(([k, v]) => [el("kbd", {}, k), el("span", {}, v)])), el("p", { className: "quiet small" }, "No shortcut approves or starts anything. Those always need a click on a reviewed dialog.")] });
}

document.addEventListener("keydown", ev => {
  if ($("#app").classList.contains("gate")) return;
  if ((ev.ctrlKey || ev.metaKey) && !ev.altKey && ev.key.toLowerCase() === "k") { ev.preventDefault(); openPalette(); return; }
  if (ev.key === "Escape" && chatOn() && !$("#drawer").hidden && !$("dialog[open]")) openAssistant();
  const typing = ev.target.closest("input, textarea, select");
  if (ev.altKey && !ev.ctrlKey && !ev.metaKey) {
    const k = ev.key.toLowerCase();
    if (/^[1-9]$/.test(k)) { ev.preventDefault(); go(ORDER[Number(k) - 1]); }
    else if (k === "0") { ev.preventDefault(); go("console"); }
    else if (k === "j") { ev.preventDefault(); if (chatOn()) openAssistant(); }
    else if (k === "p" && current === "move") { ev.preventDefault(); $("#pause-resume")?.click(); }
    else if (k === "r" && current === "move") { ev.preventDefault(); $("#retry-failed")?.click(); }
    return;
  }
  if (ev.key === "?" && !typing && !$("dialog[open]")) { ev.preventDefault(); showShortcuts(); }
});

async function start() {
  buildChrome();
  // Read before anything navigates: go() rewrites the address.
  const routed = location.hash.replace(/^#\//, "").split("/")[0];
  S.doctor = await quiet("doctor").catch(() => ({ cli: null, token: false }));
  if (!S.doctor.cli || !S.doctor.configured || !(S.doctor.token || S.doctor.environment || S.doctor.session)) return go("setup");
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
  const home = chatOn() ? "console" : "accounts";
  const back = Object.hasOwn(SCREENS, routed) && routed !== "setup" && (routed !== "console" || chatOn()) ? routed : null;
  await go(back ?? (resumable ? "move" : home));
  welcomeBack(resumable);
}

// A new app session that finds Google accounts still connected asks once: keep them or start
// fresh. Asked once per app start (sessionStorage survives a reload, not a restart).
async function welcomeBack(unfinished) {
  try {
    if (sessionStorage.getItem("fresh-asked")) return;
    sessionStorage.setItem("fresh-asked", "1");
  } catch { return; }
  const got = await quiet("accounts").catch(() => null);
  if (!got?.source && !got?.dest) return;
  S.accounts = got;
  refreshChrome();
  offerFreshStart({ title: "Welcome back", unfinished, onDone: (fresh, signedOut) => {
    if (signedOut) go("setup");
    else if (fresh) go("accounts");
  } });
}
window.addEventListener("unhandledrejection", e => { e.preventDefault(); if (!$("#live").textContent) say(String(e.reason), true); });
start();
