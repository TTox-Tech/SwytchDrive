// Shared helpers. Every string from Google, Swytchcode or an assistant goes in with textContent.
import { invoke } from "./vendor/tauri/core.js";
import { listen } from "./vendor/tauri/event.js";

export const $ = (s, root = document) => root.querySelector(s);
export const $$ = (s, root = document) => [...root.querySelectorAll(s)];

// Invisible and direction-changing characters (bidi overrides and isolates, zero-width spaces,
// line separators, tag characters). A Drive file can be named "invoice\u202Efdp.exe" so it reads
// "invoiceexe.pdf". Show them as a visible code instead. ZWJ and ZWNJ stay: Indic scripts and
// emoji need them, and they cannot reorder text.
const HIDDEN = /[\u00AD\u061C\u180E\u200B\u200E\u200F\u2028-\u202E\u2060-\u206F\uFEFF\uFFF9-\uFFFB]|\uDB40[\uDC00-\uDC7F]/g;
export const reveal = s => s.replace(HIDDEN, c => `⟨U+${c.codePointAt(0).toString(16).toUpperCase().padStart(4, "0")}⟩`);

/** el("button", {className: "primary", onclick}, "Label", child...) */
export function el(tag, props = {}, ...kids) {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v == null || v === false) continue;
    const shown = typeof v === "string" && (k === "title" || k === "textContent" || k.startsWith("aria")) ? reveal(v) : v;
    if (k.startsWith("aria") || k.startsWith("data-") || k === "role" || k === "for") n.setAttribute(k.replace(/^aria([A-Z])/, (_, c) => "aria-" + c.toLowerCase()), shown);
    else n[k] = shown;
  }
  n.append(...kids.flat().filter(k => k != null && k !== false).map(k => (typeof k === "string" ? reveal(k) : k)));
  return n;
}

// VNC runs the app on a different computer. Copy only on a deliberate click.
export function signInLink(url) {
  const field = el("input", { value: url, readOnly: true, spellcheck: false, ariaLabel: "Sign-in link", onfocus: e => e.target.select() });
  const hint = el("p", { className: "quiet small", role: "status" }, "The sign-in page did not open by itself. Open this private link once in your own browser.");
  const copy = button("Copy sign-in link", async () => {
    field.focus();
    field.select();
    try {
      await navigator.clipboard.writeText(url);
      hint.textContent = "Paste once into your own browser. Keep this window open.";
    } catch {
      hint.textContent = "Press Ctrl+C to copy the selected link, then paste it into your own browser.";
    }
  });
  return el("div", { className: "field" }, hint, field, copy);
}

// Square line icons, 24 grid, drawn with paths only.
const PATHS = {
  studio: "M4 4H20V20H4Z M4 10H20 M10 10V20 M14 15L16 17L19 13",
  shield: "M12 2L21 6V12Q21 18 12 22Q3 18 3 12V6Z M8 12L11 15L16 9",
  rail: "M3 4H21V20H3Z M9 4V20",
  power: "M3 4H21V20H3Z M7 9L10 12L7 15 M13 15H17",
  accounts: "M5 21V17L8 14H16L19 17V21 M8 3H16V10H8Z",
  inventory: "M3 4H21V20H3Z M3 13H21 M7 17H9 M15 17H17",
  plan: "M4 3H20V21H4Z M8 8H9 M13 8H16 M8 12H9 M13 12H16 M8 16H9 M13 16H16",
  move: "M3 8H20L16 4 M21 16H4L8 20",
  verify: "M3 4H16 M3 4V20H19V14 M8 11L12 15L21 6",
  approvals: "M5 3H19 M5 21H19 M7 3V7L17 17V21 M17 3V7L7 17V21",
  log: "M4 3H20V21H4Z M8 8H16 M8 12H16 M8 16H12",
  settings: "M3 6H7 M12 6H21 M7 4H12V8H7Z M3 17H13 M18 17H21 M13 15H18V19H13Z",
  mail: "M3 5H21V19H3Z M3 5L12 13L21 5",
  lock: "M5 10H19V21H5Z M8 10V4H16V10 M12 14V17",
  cube: "M12 2L21 7V17L12 22L3 17V7Z M3 7L12 12L21 7 M12 12V22",
  keys: "M2 5H22V19H2Z M6 10H7M11 10H12M16 10H17M8 15H16",
  check: "M4 12L9 17L20 6",
  block: "M5 5L19 19 M19 5L5 19",
  wait: "M6 3H18 M6 21H18 M7 3V7L12 12L17 7V3 M7 21V17L12 12L17 17V21",
  info: "M12 3V3.01 M12 8V21 M9 21H15",
  right: "M9 5L16 12L9 19",
  down: "M5 9L12 16L19 9",
  close: "M5 5L19 19 M19 5L5 19",
  edit: "M4 20H8L19 9L15 5L4 16Z M13 7L17 11",
};
export function icon(name, size = 18) {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  for (const [k, v] of Object.entries({ width: size, height: size, viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": 2, "stroke-linecap": "square", "stroke-linejoin": "miter", "aria-hidden": "true" })) s.setAttribute(k, v);
  const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
  p.setAttribute("d", PATHS[name]);
  s.append(p);
  return s;
}

/** Status chip: icon plus label, never color alone. kind: ok | bad | pending | info | quiet */
export function chip(kind, label) {
  const glyph = { ok: "check", bad: "block", pending: "wait", info: "info", quiet: "info" }[kind];
  return el("span", { className: `state ${kind}` }, icon(glyph, 15), label);
}

export function button(label, onclick, { primary = false, flat = false, disabled = false, ico, title } = {}) {
  return el("button", { type: "button", className: primary ? "primary" : flat ? "flat" : "", onclick, disabled, title }, ico ? icon(ico, 16) : null, label);
}

/** Run an async action with the button busy (same width, no repeat clicks). */
export async function busy(btn, fn) {
  if (btn.getAttribute("aria-busy") === "true") return;
  btn.setAttribute("aria-busy", "true");
  btn.disabled = true;
  try { return await fn(); } finally { btn.removeAttribute("aria-busy"); btn.disabled = false; }
}

let liveTimer;
/** Polite status message, held 6 s. Nothing depends on it: critical errors also stay inline. */
export function say(text, error = false) {
  const live = $("#live");
  live.className = error ? "error" : "";
  live.textContent = text;
  clearTimeout(liveTimer);
  liveTimer = setTimeout(() => (live.textContent = ""), 6000);
}

export { listen };

// Record fixed operation names and numeric counts only. Never capture IPC data or errors.
export const activity = [];
let frame;
function record(operation, outcome) {
  activity.push([new Date().toLocaleTimeString(), operation.replaceAll("_", " "), outcome]);
  if (activity.length > 200) activity.shift();
  if (!frame && $("#activity")) frame = requestAnimationFrame(() => {
    frame = null;
    $("#activity")?.onactivity?.();
  });
}
for (const prefix of ["", "mail-"]) {
  const label = prefix ? "Gmail move" : "Drive move";
  for (const eventName of ["progress", "finished", "failed"]) {
    listen(prefix + eventName, ({ payload }) => {
      if (eventName === "failed") return record(label, "Failed");
      const p = eventName === "finished" ? payload.progress : payload;
      const count = key => Number.isSafeInteger(p[key]) ? p[key] : 0;
      record(label, `${eventName === "finished" ? "Stopped · " : ""}${count("done")}/${count("total")} · ${count("failed")} failed · ${count("waiting")} held`);
    });
  }
}

/** Call the Rust core. Errors come back as plain text, shown with say() and rethrown. */
export async function call(cmd, args) {
  try { return await quiet(cmd, args); } catch (e) { say(String(e), true); throw e; }
}
/** Same, without the toast: for polling and checks where failure is expected. */
export async function quiet(cmd, args) {
  record(cmd, "Started");
  try {
    const result = await invoke(cmd, args);
    const partial = cmd === "accounts" && (result?.source_issue || result?.dest_issue);
    record(cmd, partial ? "Account unavailable" : ["start_move", "mail_start"].includes(cmd) ? "Accepted" : "Returned");
    return result;
  } catch (error) {
    record(cmd, ["confirm", "mail_confirm"].includes(cmd) ? "Unconfirmed" : "Failed");
    throw error;
  }
}

export function head(title, stateChip, loc, ...actions) {
  return el("div", { className: "head" },
    el("div", {}, el("div", { className: "titleline" }, el("h1", { id: "screen-title" }, title), stateChip), loc ? el("div", { className: "loc" }, ...[].concat(loc).map(x => typeof x === "string" ? el("span", {}, x) : x)) : null),
    el("div", { className: "actions" }, ...actions));
}

export function metrics(list) {
  return el("div", { className: "metrics" }, ...list.map(([label, value]) => el("div", { className: "metric" }, el("span", { className: "label" }, label), el("span", { className: "big" }, String(value)))));
}

export function notice(text, kind = "", ...actions) {
  return el("div", { className: `notice ${kind}` }, el("p", {}, text), ...actions);
}

/** Native table with header row; rows are arrays of cells (string, Node or {num: v}). */
export function table(headers, rows, caption) {
  const cell = (c, tag) => {
    if (c instanceof Node) return el(tag, {}, c);
    if (c && typeof c === "object" && "num" in c) return el(tag, { className: "num" }, String(c.num));
    if (c && typeof c === "object" && "note" in c) return el(tag, { className: "note" }, c.note ?? "");
    if (c && typeof c === "object" && "name" in c) return el(tag, { className: "name", title: c.name }, c.name);
    return el(tag, {}, c ?? "");
  };
  // A wide table scrolls sideways: keyboard users must be able to focus it to scroll (WCAG 2.1.1).
  return el("div", { className: "scroller", tabIndex: 0, role: "region", ariaLabel: caption || headers.join(", ").replaceAll("#", "") }, el("table", {},
    caption ? el("caption", { className: "sr" }, caption) : null,
    el("thead", {}, el("tr", {}, ...headers.map(h => { const th = el("th", { scope: "col" }, h.replace(/^#/, "")); if (h.startsWith("#")) th.className = "num"; return th; }))),
    el("tbody", {}, ...rows.map(r => r instanceof Node ? r : el("tr", {}, ...r.map(c => cell(c, "td")))))));
}

/** Labelled meter. value/max in the same unit; unknown max shows an indeterminate bar. */
export function meter(label, value, max, text) {
  const pct = max ? Math.min(100, (value / max) * 100) : 0;
  const bar = el("div", { className: "track", role: "progressbar", ariaLabel: label, "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuetext": text });
  if (max) bar.setAttribute("aria-valuenow", Math.round(pct));
  bar.append(el("div", { className: "fill" + (max && value > max ? " over" : ""), style: `width:${pct}%` }));
  return bar;
}

/** Modal dialog. Focus starts on the first action, which must be the safe one (Cancel / Back). */
export function dialog({ title, body, actions, wide = false }) {
  const d = $("#dialog");
  d.className = wide ? "wide" : "";
  d.replaceChildren(
    el("div", { className: "dialoghead" }, el("h2", { id: "dialog-title" }, title), button("Close", () => d.close(), { flat: true, ico: "close" })),
    el("div", { className: "content" }, ...[].concat(body)),
    actions?.length ? el("div", { className: "dialogfoot" }, ...actions) : null);
  d.showModal();
  (actions?.[0] ?? $("button", d)).focus();
  return d;
}

export const plural = (n, one, many = one + "s") => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;
export const n = v => Number(v).toLocaleString("en-US");

/** Never echo a CLI response, login link or OAuth state in a connection error. */
export function connectionProblem(error, polling = false) {
  const message = String(error).toLowerCase();
  if (message.includes("browser launch failed")) return "Browser launch failed. Check your default browser and click Connect again.";
  if (message.includes("setup_required")) return "Provider setup required. Configure this integration in Swytchcode first.";
  if (message.includes("plan_limit")) return "Check the Swytchcode workspace limit or provider app requirements.";
  if (message.includes("blocked by")) return "Swytchcode blocked this check. Inspect the effective policy and audit.";
  if (message.includes("needs approval") || message.includes("waiting for approval")) return "This check needs approval in Swytchcode.";
  if (message.includes("wrong account") || message.includes("you typed")) return "Google returned a different account. Retry with the intended email.";
  if (message.includes("no usable https")) return "Missing sign-in link. Check the desktop build and Swytchcode version.";
  if (message.includes("another swytchdrive")) return "Wait for the active migration to finish before changing accounts.";
  return polling ? null : "Could not start sign-in. Check Swytchcode login, enabled methods and tenant access.";
}
