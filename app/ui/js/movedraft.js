// The move being set up in this window: from, to, name and options. The folders and their methods
// stay in S (picked, per, mode), which Scan edits. toSpec() writes it all as the one saved spec, so
// the chat, the command line and this window describe the same move (F-110).
import { quiet, listen, reveal, n } from "./ui.js";
import { S } from "./state.js";
import { t } from "./strings.js";

export const LIMIT = 200;  // the most folders one spec can name
const blank = () => ({ name: "", source: null, destination: null, include: [], exclude: [], conflicts: "keep_both", verify: "checksum", every: 0, max: null, ownedOnly: false, filter: {}, share: { people: [], email: false }, all: false });
export const D = blank();

export const isDrive = p => p?.kind === "google_drive";
export const samePlace = (a, b) => !!a && !!b && a.kind === b.kind && (isDrive(a) ? a.account?.toLowerCase() === b.account?.toLowerCase() : a.name === b.name);
export const placeName = p => p?.account ?? p?.name ?? "";
/** "drive" and "storage" can run. "mixed" cannot yet; "" is not complete. */
export const route = () => !D.source || !D.destination ? "" : isDrive(D.source) && isDrive(D.destination) ? "drive" : isDrive(D.source) || isDrive(D.destination) ? "mixed" : "storage";

let read = false, savedName = "";
/** A name that came with the saved spec describes its folders. Drop it once they change. */
export const forgetName = () => { if (D.name === savedName) D.name = ""; };
/** Read the saved spec again, for a repeat run that starts from a new scan. */
export const rereadDraft = () => { read = false; };
/** Another account's turn: everything in it, and nothing left over from the account before.
 *  `keep` false: the saved spec is read again next. */
export function freshAccount(keep = true) {
  read = keep;
  savedName = "";
  S.picked.clear();
  S.per = {};
  Object.assign(D, blank(), { all: true });
}
listen("agent-files", () => { if (!S.picked.size) read = false; });  // the agent may have saved a newer one

/** Something in it can go: it is not wholly owned by someone else. */
export const movable = x => !x.reason && !(x.restricted && x.restricted === x.files);

/** Start from the saved spec, unless this window already chose something. */
export async function openDraft() {
  if (!read) {
    read = true;
    const spec = (await quiet("spec_current").catch(() => null))?.spec;
    // Folder ids and people belong to one account. Signed in to another, the saved spec does not fit.
    const here = S.accounts.source?.email, other = spec && isDrive(spec.source) && here && here.toLowerCase() !== spec.source.account?.toLowerCase();
    if (spec && !other && !S.picked.size && !D.include.length) {
      savedName = spec.name;
      Object.assign(D, { name: spec.name, source: spec.source, destination: spec.destination, conflicts: spec.conflicts, verify: spec.verify,
        every: spec.schedule.kind === "delta" ? spec.schedule.every_hours : 0, max: spec.scope.max_items ?? null, ownedOnly: !!spec.scope.owned_only, filter: spec.scope.filter ?? {}, share: { people: spec.share?.people ?? [], email: !!spec.share?.email } });
      if (isDrive(spec.source)) {
        S.mode = spec.method;
        S.picked = new Set(spec.scope.include);
        D.all = !S.picked.size;
        S.per = { ...(spec.methods ?? {}), ...Object.fromEntries((spec.scope.exclude ?? []).map(id => [id, "exclude"])) };
      } else { D.include = spec.scope.include; D.exclude = spec.scope.exclude ?? []; }
    }
  }
  if (D.all && S.scan) { D.all = false; if (!S.picked.size) S.scan.top.filter(movable).forEach(x => S.picked.add(x.id)); }
  // A Google side always means the account that is signed in for that side now.
  for (const [side, key] of [["source", "source"], ["dest", "destination"]]) {
    const email = S.accounts[side]?.email;
    if (!D[key] || isDrive(D[key])) D[key] = email ? { kind: "google_drive", account: email } : null;
  }
}

/** "Photos and Work to new@example.org", unless the person named it. */
export function moveName() {
  if (D.name.trim()) return D.name.trim();
  const names = [...S.picked].map(id => S.nodes.get(id)?.name).filter(Boolean);
  const what = route() === "storage" ? D.include.map(p => p.replace(/\/+$/, "")) : names;
  return what.length || route() === "storage" ? nameFrom(what, placeName(D.destination)) : t("draft.new");
}
export function nameFrom(what, to) {
  const list = what.length === 0 ? t("draft.everything") : what.length === 1 ? what[0] : what.length === 2 ? t("draft.two", { a: what[0], b: what[1] }) : t("draft.many", { a: what[0], n: n(what.length - 1) });
  const room = 76 - to.length, short = [...reveal(list)];
  return t("draft.name", { what: short.length > room ? `${short.slice(0, room - 1).join("")}…` : short.join(""), to });
}

export const filtered = () => Object.keys(D.filter).length > 0;
export function toSpec() {
  const drive = route() === "drive", spec = {
    version: 1, name: moveName(), source: D.source, destination: D.destination, scope: { include: [...D.include], exclude: [...D.exclude] },
    method: drive ? S.mode : "copy", conflicts: drive ? D.conflicts : "skip", verify: isDrive(D.destination) && D.verify === "read_back" ? "checksum" : D.verify,
    schedule: D.every ? { kind: "delta", every_hours: D.every } : { kind: "once" },
  };
  if (drive) {
    // Every movable top folder ticked means everything, so a later run takes new folders too.
    const top = (S.scan?.top ?? []).filter(movable), all = top.length > 0 && top.every(x => S.picked.has(x.id));
    spec.scope = { include: all ? [] : [...S.picked], exclude: Object.keys(S.per).filter(id => ["exclude", "review"].includes(S.per[id])) };
    const own = Object.entries(S.per).filter(([, m]) => m === "copy" || m === "transfer");
    if (own.length) spec.methods = Object.fromEntries(own);
  }
  // "photos" typed without its slash still means the folder.
  if (!drive) for (const k of ["include", "exclude"]) spec.scope[k] = spec.scope[k].map(p => `${p.replace(/^\/+|\/+$/g, "")}/`).filter(p => p !== "/");
  if (D.max) spec.scope.max_items = D.max;
  if (drive && D.ownedOnly) spec.scope.owned_only = true;
  if (drive && filtered()) spec.scope.filter = D.filter;
  if (drive && D.share.people.length) spec.share = D.share.email ? D.share : { people: D.share.people };
  return spec;
}
export const tooMany = spec => spec.scope.include.length + spec.scope.exclude.length > LIMIT || Object.keys(spec.methods ?? {}).length > LIMIT;
