// The person's own rules, in plain words. Swytchcode's policy is separate and always applies.
import { quiet, confirm } from "./ui.js";
import { S } from "./state.js";
import { t } from "./strings.js";

export const FIELDS = {
  type: ["Any", "PDF", "XLSX", "JPG", "DOCX", "MP4"],
  action: ["Any", "Copy", "Transfer"],
  effect: ["Review", "Block"],
};
export const blankRule = () => ({ name: "", folder: "", type: "Any", action: "Any", effect: "Review" });

/** Exactly the five fields, each with a value the app knows. */
export function validRule(v) {
  return !!v && typeof v === "object" && Object.keys(v).length === 5 &&
    typeof v.name === "string" && !!v.name.trim() && v.name.length <= 80 &&
    typeof v.folder === "string" && v.folder.length <= 80 &&
    Object.entries(FIELDS).every(([key, values]) => values.includes(v[key]));
}
export const sameName = (a, b) => a.name.trim().toLowerCase() === b.name.trim().toLowerCase();
export const sameRule = (a, b) => ["name", "folder", "type", "action", "effect"].every(k => a[k] === b[k]);

/** "PDF files in folders with “Legal”, copies only" */
export function appliesTo(r) {
  const files = r.type === "Any" ? t("rules.anyFile") : t("rules.files", { type: r.type });
  const where = r.folder.trim() ? t("rules.inFolder", { files, folder: r.folder.trim() }) : t("rules.anywhere", { files });
  return r.action === "Any" ? where : t(`rules.only.${r.action}`, { where });
}

/** The same check the app makes on a plan: the folder path contains the text, and leaving out wins. */
export function decide(rules, { folder, name, action }) {
  const hits = rules.filter(r => (r.action === "Any" || r.action === action) && (r.type === "Any" || name.toUpperCase().endsWith(`.${r.type}`)) &&
    folder.toLowerCase().includes(r.folder.trim().toLowerCase()));
  return (hits.find(r => r.effect === "Block") ?? hits[0])?.effect ?? null;
}

const change = async (rule, operation, revision, replaces = null) => {
  const library = await quiet("studio_update", { rule, operation, revision, replaces });
  if (operation !== "save" && operation !== "forget") S.plan = null;  // built under the old rules
  return library;
};
export const saveRule = (rule, library) => change(rule, "save", library.revision);
export const forgetRule = (rule, library) => change(rule, "forget", library.revision);

/** Ask, then turn a rule on. `replaces` is the version of it that is on now. done() follows a change. */
export function turnOn(rule, library, done, { replaces = null, matches = null } = {}) {
  return confirm({ title: t("rules.onAsk", { name: rule.name }), text: [t(`rules.onText.${rule.effect}`, { what: appliesTo(rule) }), matches].filter(Boolean),
    note: t("rules.onNote"), yes: t("rules.on"), run: async () => { await change(rule, "activate", library.revision, replaces); done(); } });
}
export function turnOff(rule, library, done) {
  return confirm({ title: t("rules.offAsk", { name: rule.name }), text: t("rules.offText"), note: t("rules.offNote"), yes: t("rules.off"),
    run: async () => { await change(rule, "retire", library.revision); done(); } });
}
