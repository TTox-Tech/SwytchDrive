// Errors as a person reads them: a short title, what to do and a code. The original text waits
// behind Details. The app ends every known error with "E-xxx: fix"; the titles come from the same
// catalogue (crates/core/src/errors.rs, docs/ERRORS.md).
import { invoke } from "./vendor/tauri/core.js";
import { el, button } from "./ui.js";
import { t } from "./strings.js";

const CODED = /(?:^|\n)(E-\d{3}): ([^\n]*)$/;
let codes = [];
/** Read the catalogue. Until it is here, an error shows its fix and code without the title. */
export const loadCodes = async () => { codes = await invoke("error_codes").catch(() => null) ?? []; return codes; };

/** { code, title, fix, raw } of an error; code is null for a plain message. */
function read(e) {
  const all = String(e?.message ?? e), m = all.match(CODED);
  if (!m) return { code: null, raw: all };
  return { code: m[1], title: codes.find(c => c.code === m[1])?.title, fix: m[2], raw: all.slice(0, m.index) };
}
/** The original text without the code line. Look for words in this, never in the fix. */
export const reason = e => read(e).raw;

const sentence = s => s && s.charAt(0).toUpperCase() + s.slice(1);

/** One line of text, for a place that takes no more. */
export function brief(e) {
  const p = read(e);
  return p.code ? `${p.title ? `${p.title}. ` : ""}${p.fix.replaceAll("`", "")} (${p.code})` : sentence(p.raw);
}

/** The window's own words for an error, with its code when it has one. */
export const withCode = (text, e) => { const { code } = read(e); return code ? `${text} (${code})` : text; };

/** A fix as nodes: its `commands` in code type. */
export const fixText = fix => fix.split("`").map((part, i) => i % 2 ? el("code", {}, part) : part);

/** The whole message. The original text only shows when the person opens Details. */
export function problem(e) {
  const p = read(e);
  if (!p.code) return el("span", {}, sentence(p.raw));
  const copy = button(t("problem.copy"), async () => {
    try { await navigator.clipboard.writeText(`${p.code}\n${p.raw}`); copy.textContent = t("problem.copied"); } catch { /* the text can still be selected */ }
  }, { flat: true });
  return el("div", { className: "problem" }, p.title ? el("strong", {}, p.title) : null, el("span", {}, ...fixText(p.fix)), el("code", {}, p.code),
    p.raw ? el("details", {}, el("summary", {}, t("problem.details")), el("pre", { className: "cmd", tabIndex: 0 }, p.raw), copy) : null);
}
export const showProblem = (out, e) => out.replaceChildren(problem(e));

/** For a table cell: title and code, the original text on hover. The item's own page has it all. */
export function problemCell(note) {
  const p = read(note ?? "");
  return p.code ? el("span", { title: p.raw }, `${p.title ?? p.fix} (${p.code})`) : p.raw;
}
