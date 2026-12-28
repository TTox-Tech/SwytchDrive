// Shared helpers. Every string from Google, Swytchcode or an assistant goes in with textContent.
import { invoke } from "./vendor/tauri/core.js";
import { listen } from "./vendor/tauri/event.js";
import { problem, reason, showProblem, withCode } from "./problem.js";
import { t } from "./strings.js";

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
  const field = el("input", { value: url, readOnly: true, spellcheck: false, ariaLabel: t("signin.link"), onfocus: e => e.target.select() });
  const hint = el("p", { className: "quiet small", role: "status" }, t("signin.manual"));
  const copy = button(t("signin.copy"), async () => {
    field.focus();
    field.select();
    try {
      await navigator.clipboard.writeText(url);
      hint.textContent = t("signin.copied");
    } catch {
      hint.textContent = t("signin.copyKey");
    }
  });
  return el("div", { className: "field" }, hint, field, copy);
}

// Square line icons, 24 grid, drawn with paths only.
const PATHS = {
  check: "M4 12L9 17L20 6",
  block: "M5 5L19 19 M19 5L5 19",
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

/** Status chip: a dot plus its label, never color alone. kind: ok | bad | pending | info | quiet */
export function chip(kind, label) {
  return el("span", { className: `state ${kind}` }, el("span", { className: "dot", ariaHidden: "true" }), label);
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
/** Polite status message (text or a node), held 6 s. Nothing depends on it: critical errors also stay inline. */
export function say(text, error = false) {
  const live = $("#live");
  live.className = error ? "error" : "";
  live.replaceChildren(text);
  clearTimeout(liveTimer);
  // An error whose details are being read stays until they are closed.
  const clear = () => { if (live.querySelector("details[open]")) liveTimer = setTimeout(clear, 6000); else live.replaceChildren(); };
  liveTimer = setTimeout(clear, 6000);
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
  const label = prefix ? t("session.gmail") : t("session.drive");
  for (const eventName of ["progress", "finished", "failed"]) {
    listen(prefix + eventName, ({ payload }) => {
      if (eventName === "failed") return record(label, "Failed");
      const p = eventName === "finished" ? payload.progress : payload;
      const count = key => Number.isSafeInteger(p[key]) ? p[key] : 0;
      record(label, `${eventName === "finished" ? "Stopped · " : ""}${count("done")}/${count("total")} · ${count("failed")} failed · ${count("waiting")} held`);
    });
  }
}

/** Call the Rust core. An error is shown with say() and rethrown. */
export async function call(cmd, args) {
  try { return await quiet(cmd, args); } catch (e) { say(problem(e), true); throw e; }
}
/** Same, without the toast: for polling and checks where failure is expected. */
export async function quiet(cmd, args) {
  record(cmd, "Started");
  try {
    const result = await invoke(cmd, args);
    const partial = cmd === "accounts" && (result?.source_issue || result?.dest_issue);
    record(cmd, partial ? t("session.partial") : ["start_move", "mail_start"].includes(cmd) ? "Accepted" : "Returned");
    return result;
  } catch (error) {
    record(cmd, ["confirm", "mail_confirm"].includes(cmd) ? "Unconfirmed" : "Failed");
    throw error;
  }
}

// The shell adds its part to every screen head: a shared title, the view switch, step links or tabs.
let addToHead = () => ({});
export const setFrame = fn => { addToHead = fn; };
/** What the shell adds, for a screen that draws its own head. */
export const shellParts = () => addToHead();
export function head(title, stateChip, loc, ...actions) {
  const { place, end, under } = addToHead();
  return el("header", {}, el("div", { className: "head" },
    el("div", {}, el("div", { className: "titleline" }, el("h1", { id: "screen-title" }, place ?? title), stateChip), loc ? el("div", { className: "loc" }, ...[].concat(loc).map(x => typeof x === "string" ? el("span", {}, x) : x)) : null),
    el("div", { className: "actions" }, ...actions, end)), under);
}

/** The head of a page under another one: a way back, its own title, its own actions. */
export function subhead(parent, back, title, note, ...actions) {
  return el("header", {}, button(t("page.back", { parent }), back, { flat: true }), el("div", { className: "head" },
    el("div", {}, el("h1", { id: "screen-title" }, title), note ? el("p", { className: "quiet small" }, note) : null), el("div", { className: "actions" }, ...actions)));
}

/** One line of a settings or account page: what it is, its value with a quiet note, and its buttons. */
export function line(label, value, note, ...actions) {
  return el("div", { className: "line", role: "group", ariaLabel: label }, el("div", { className: "quiet" }, label),
    el("div", {}, el("div", {}, value), note ? el("small", {}, note) : null), el("div", { className: "actions" }, ...actions));
}
export const lines = (...rows) => el("div", { className: "linelist" }, ...rows);

/** An on/off switch. change(on) may throw: the switch then goes back. */
export function toggle(label, checked, change, { disabled = false } = {}) {
  const input = el("input", { type: "checkbox", role: "switch", checked, disabled, ariaLabel: label });
  input.onchange = async () => {
    input.disabled = true;
    try { await change(input.checked); } catch { input.checked = !input.checked; }
    input.disabled = disabled;
  };
  return input;
}

/** A question before a change. run() does it; its error is shown in place and nothing closes. */
export function confirm({ title, text, note, yes, no = t("page.cancel"), run, roomy = false, extra = [] }) {
  const out = el("p", { role: "status", className: "small bad" });
  const d = dialog({ title, body: [...[].concat(text).map(x => typeof x === "string" ? el("p", {}, x) : x), note ? el("p", { className: "quiet small" }, note) : null, out].filter(Boolean),
    actions: [button(no, () => d.close()), ...extra, button(yes, ev => busy(ev.currentTarget, async () => {
      out.textContent = "";
      try { if (await run(out) !== false) d.close(); } catch (e) { showProblem(out, e); }
    }), { primary: true })] });
  if (roomy) d.classList.add("roomy");
  return d;
}

/** A saved UTC time in this computer's own time: the clock for today, the date too for older ones. */
export function when(iso) {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return iso ?? "";
  const time = at.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false });
  return at.toDateString() === new Date().toDateString() ? time : `${at.toLocaleDateString([], { day: "numeric", month: "short" })}, ${time}`;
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
  // A closed dialog is emptied, so work that watches its own part of it (a sign-in that polls) stops.
  d.onclose = () => { if (!d.open) d.replaceChildren(); };
  d.showModal();
  (actions?.[0] ?? $("button", d)).focus();
  return d;
}

export const plural = (n, one, many = one + "s") => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;
export const n = v => Number(v).toLocaleString("en-US");

/** Never echo a CLI response, login link or OAuth state in a connection error. */
export function connectionProblem(error, polling = false) {
  const text = connectionText(reason(error).toLowerCase(), polling);
  return text && withCode(text, error);
}
function connectionText(message, polling) {
  if (message.includes("browser launch failed")) return t("signin.noBrowser");
  if (message.includes("setup_required")) return t("signin.setup");
  if (message.includes("plan_limit")) return t("signin.limit");
  if (message.includes("blocked by")) return t("signin.blocked");
  if (message.includes("needs approval") || message.includes("waiting for approval")) return t("signin.approval");
  if (message.includes("you typed") && message.includes("may still")) return t("signin.wrongKept");
  if (message.includes("wrong account") || message.includes("you typed")) return t("signin.wrong");
  if (message.includes("no usable https")) return t("signin.noLink");
  if (message.includes("refused the saved api key")) return t("signin.keyRefused");
  if (message.includes("not signed in to swytchcode")) return t("signin.signedOut");
  if (message.includes("no swytchcode workspace")) return t("signin.noWorkspace");
  if (message.includes("swytchcode can't be reached")) return t("signin.offline");
  if (!polling && message.includes("swytchdrive is busy")) return t("signin.busy");
  if (message.includes("another swytchdrive")) return t("signin.moving");
  return polling ? null : t("signin.failed");
}
