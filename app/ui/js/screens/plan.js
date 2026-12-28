// 3. Plan: what will move, how, and what stays. Building it changes nothing. Every choice here is
// written to the one saved spec, and the plan is built from exactly that spec.
import { el, button, call, quiet, busy, head, notice, table, dialog, say, n } from "../ui.js";
import { S } from "../state.js";
import { go, refreshChrome } from "../app.js";
import { askToNotify } from "../notify.js";
import { D, filtered, openDraft, freshAccount, moveName, nameFrom, placeName, route, toSpec, tooMany, isDrive } from "../movedraft.js";
import { TRY } from "./trial.js";
import { confirmStorage, storageStatus, size } from "./storage.js";
import { H, NONE, inWords, isSet, saveHours } from "../hours.js";
import { callsLeft } from "../usage.js";
import { problem } from "../problem.js";
import { t, plural } from "../strings.js";

let built = null;  // storage plan last built, with the spec hash it came from
const facts = rows => el("dl", {}, ...rows.filter(Boolean).map(([k, v]) => el("div", {}, el("dt", {}, t(k)), el("dd", {}, v))));
const summary = (title, rows) => el("aside", { className: "box summary", ariaLabel: t("plan.summary") }, el("div", { className: "boxhead" }, el("h2", {}, title)), facts(rows));

// Google takes in 750 GB of copies a day per account. Changing the owner moves no data.
const copyTime = p => !p.copy_days ? t("plan.timeNone") : p.copy_days === 1 ? t("plan.timeDay") : t("plan.timeDays", { d: p.copy_days });

const CONFLICTS = ["keep_both", "skip"], VERIFY = ["size", "checksum", "read_back"], EVERY = [0, 6, 12, 24, 72, 168];
const choice = (label, list, current, name, onPick, off = () => false) => {
  const s = el("select", {}, ...list.map(v => el("option", { value: String(v), selected: v === current, disabled: off(v) }, name(v))));
  s.onchange = () => onPick(s.value);
  return el("label", { className: "field" }, el("span", {}, t(label)), s);
};
const every = v => !v ? t("plan.once") : v === 24 ? t("plan.daily") : t("plan.everyHours", { h: v });

function options(rerender) {
  const drive = isDrive(D.destination);
  const list = EVERY.includes(D.every) ? EVERY : [...EVERY, D.every].sort((a, b) => a - b);
  const set = (key, v) => { D[key] = v; rerender(); };
  return el("section", { ariaLabel: t("plan.options") },
    el("div", { className: "sectionhead" }, el("h2", {}, t("plan.options")), el("div", { className: "row" }, button(t("hours.title"), () => whenAndHowFast(rerender), { flat: true }), button(t("plan.allOptions"), () => allOptions(rerender), { flat: true }))),
    el("div", { className: "threecol" },
      choice("plan.conflicts", CONFLICTS, drive ? D.conflicts : "skip", v => t(`plan.conflict.${v}`), v => set("conflicts", v), v => !drive && v === "keep_both"),
      choice("plan.verify", VERIFY, D.verify, v => t(`plan.verify.${v}`), v => set("verify", v), v => drive && v === "read_back"),
      choice("plan.repeat", list, D.every, every, v => set("every", Number(v)))),
    isSet() ? el("p", { className: "small" }, inWords()) : null,
    el("p", { className: "quiet small" }, t("plan.neverOverwrite")), D.every ? el("p", { className: "quiet small" }, t("hours.repeat")) : null);
}

function whenAndHowFast(rerender) {
  const local = ms => { const d = new Date(ms - new Date(ms).getTimezoneOffset() * 60000); return d.toISOString().slice(0, 16); };
  const tonight = () => { const d = new Date(); if (d.getHours() >= 22) d.setDate(d.getDate() + 1); d.setHours(22, 0, 0, 0); return d.getTime(); };
  const later = H.start && H.start > Date.now(), radio = (value, checked) => el("label", {}, el("input", { type: "radio", name: "start", value, checked }), el("span", {}, t(`hours.start.${value}`)));
  const start = el("div", { className: "pills", role: "radiogroup", ariaLabel: t("hours.start") }, radio("now", !later), radio("tonight", false), radio("pick", !!later));
  const pick = el("input", { type: "datetime-local", value: local(later ? H.start : tonight()), ariaLabel: t("hours.start.pick"), hidden: !later });
  start.onchange = () => { pick.hidden = start.querySelector(":checked").value !== "pick"; };
  const time = (key, label) => { const i = el("input", { type: "time", value: H[key] }); return [el("label", { className: "field" }, el("span", {}, t(label)), i), i]; };
  const [fromBox, from] = time("from", "hours.from"), [toBox, to] = time("to", "hours.to");
  const weekends = el("input", { type: "checkbox", checked: H.weekends });
  const speeds = [0, 1, 5, 10, 25, 50, 100], mb = el("select", {}, ...speeds.map(v => el("option", { value: String(v), selected: v === H.mb }, v ? t("hours.mb", { n: v }) : t("hours.noLimit"))));
  const out = el("p", { role: "status", className: "small bad" });
  const save = button(t("plan.saveOptions"), () => {
    const kind = start.querySelector(":checked").value, at = kind === "tonight" ? tonight() : kind === "pick" ? new Date(pick.value).getTime() : null;
    if (kind === "pick" && !(at > Date.now())) { out.textContent = t("hours.past"); return; }
    if (!from.value !== !to.value || (from.value && from.value === to.value)) { out.textContent = t("hours.both"); return; }
    saveHours({ start: at, from: from.value, to: to.value, weekends: weekends.checked, mb: Number(mb.value) });
    d.close();
    rerender();
  }, { primary: true });
  const d = dialog({ title: t("hours.title"), body: [el("div", { className: "field" }, el("span", {}, t("hours.start")), start, pick), el("div", { className: "twocol" }, fromBox, toBox),
    el("label", { className: "row tight" }, weekends, el("span", {}, t("hours.weekends"))), isDrive(D.destination) ? null : el("label", { className: "field" }, el("span", {}, t("hours.speedLimit")), mb, el("small", {}, t("hours.speedNote"))), el("p", { className: "quiet small" }, t("hours.open")), out].filter(Boolean),
    actions: [isSet() ? button(t("hours.clear"), () => { saveHours(NONE); d.close(); rerender(); }, { flat: true }) : null, button(t("plan.cancel"), () => d.close()), save].filter(Boolean) });
}

function allOptions(rerender) {
  const name = el("input", { type: "text", maxLength: 80, value: D.name, placeholder: moveName() });
  const max = el("input", { type: "number", min: 1, step: 1, value: D.max ?? "" });
  const hours = el("input", { type: "number", min: 1, max: 168, step: 1, value: D.every || "" });
  const out = el("p", { role: "status", className: "small bad" });
  const row = (label, control, hint) => el("label", { className: "field" }, el("span", {}, t(label)), control, el("small", {}, t(hint)));
  const save = button(t("plan.saveOptions"), () => {
    const m = max.value ? Number(max.value) : null, h = hours.value ? Number(hours.value) : 0;
    if ((m !== null && !(Number.isInteger(m) && m > 0)) || !Number.isInteger(h) || h < 0 || h > 168) { out.textContent = t("plan.badNumber"); return; }
    Object.assign(D, { name: name.value.trim(), max: m, every: h });
    d.close();
    rerender();
  }, { primary: true });
  const d = dialog({ title: t("plan.options"), body: [row("plan.name", name, "plan.nameHint"), row("plan.max", max, "plan.maxHint"), row("plan.hours", hours, "plan.hoursHint"), out],
    actions: [button(t("plan.cancel"), () => d.close()), save] });
}

function compareMethods() {
  const d = dialog({ title: t("plan.which"), body: [table(["", t("method.copy"), t("method.transfer")],
    ["original", "space", "history", "people", "approval", "works"].map(k => [el("span", { className: "quiet" }, t(`plan.cmp.${k}`)), t(`plan.cmp.${k}.copy`), t(`plan.cmp.${k}.transfer`)]), t("plan.which")),
  el("p", { className: "quiet small" }, t("plan.whichNote"))], actions: [button(t("plan.done"), () => d.close(), { primary: true })] });
  d.classList.add("roomy");
}

// A method per top folder. A folder that stays, or one with both methods inside, has nothing to pick.
function methodPick(g, rerender) {
  if (!g.id || g.items === g.skipped) return t("plan.stays");
  if (g.transfer && g.copy) return t("plan.both");
  const now = S.per[g.id] ?? S.mode, pick = el("select", { ariaLabel: t("scan.methodFor", { name: g.name }) }, ...["copy", "transfer"].map(v => el("option", { value: v, selected: v === now }, t(`method.${v}`))));
  pick.onchange = () => { S.per[g.id] = pick.value; rerender(); };
  return pick;
}
const groupTable = (groups, last) => el("div", { className: "plain" }, table([t("plan.folder"), `#${t("scan.items")}`, `#${t("scan.size")}`, t("scan.method")], groups.map(g => [{ name: g.name }, { num: n(g.items) }, { num: g.size }, last(g)]), t("plan.folders")));

function staying(p) {
  if (!p.skipped.length) return null;
  const rows = p.skipped.slice(0, 100).map(s => { const at = s.lastIndexOf(": "); return at < 0 ? [{ name: s }, ""] : [{ name: s.slice(0, at) }, { note: s.slice(at + 2) }]; });
  return el("details", { className: "stay" }, el("summary", {}, plural("plan.stay", p.excluded, { n: n(p.excluded) })), el("div", { className: "plain" }, table([t("scan.name"), t("plan.reason")], rows, t("plan.stayTitle"))),
    p.excluded > rows.length ? el("p", { className: "quiet small" }, t("plan.stayMore", { n: n(rows.length) })) : null);
}

// What Google does not let a copy bring along, counted for this plan, with the choice each one has.
function keeps(p, rerender, large) {
  const b = p.left_behind, change = () => button(t("check.owner"), compareMethods, { flat: true });
  const rows = [
    p.others || D.ownedOnly ? ["check.others", p.others, D.ownedOnly ? "check.othersLeft" : "check.othersCopied", othersFlip(rerender)] : null,
    b.shared ? ["check.shared", b.shared, D.share.people.length && !large ? "check.sharedWith" : "check.sharedText", large ? "" : button(t(D.share.people.length ? "check.people" : "check.share"), () => go("people"), { flat: true })] : null,
    b.copies ? ["check.history", b.copies, "check.historyText", change()] : null,
    p.shortcuts ? ["check.shortcuts", p.shortcuts, "check.shortcutsText", ""] : null,
    b.shortcuts ? ["check.loose", b.shortcuts, "check.looseText", ""] : null,
    b.google ? ["check.google", b.google, "check.googleText", ""] : null,
  ].filter(Boolean);
  return rows.length ? el("section", {}, el("h2", {}, t("check.title")), el("div", { className: "plain" }, table([t("check.found"), `#${t("scan.items")}`, t("check.happens"), t("check.choice")],
    rows.map(([k, count, text, act]) => [t(k), { num: n(count) }, { note: text === "check.sharedWith" ? plural("check.sharedWith", D.share.people.length, { n: n(D.share.people.length) }) : t(text) }, act]), t("check.title")))) : null;
}

// Files that belong to other people: B gets copies, unless the person leaves them out.
const othersFlip = rerender => button(t(D.ownedOnly ? "plan.othersIn" : "plan.othersOut"), () => { D.ownedOnly = !D.ownedOnly; rerender(); }, { flat: true });

function confirmStart(p, name) {
  const from = S.accounts.source?.email, to = S.accounts.dest?.email, what = { n: n(p.in_scope), size: p.needed, from, to };
  const yes = button(t("plan.start"), ev => busy(ev.currentTarget, async () => { askToNotify(); d.close(); go("move", { start: true, plan: p.job }); }), { primary: true });
  const d = dialog({ title: t("plan.startTitle"), body: [
    el("p", {}, p.transfer && p.copy ? plural("plan.startBoth", p.in_scope, what) : p.transfer ? plural("plan.startTransfer", p.in_scope, what) : plural("plan.startCopy", p.in_scope, what)),
    p.transfer ? el("p", {}, plural("plan.startAccept", p.transfer, { n: n(p.transfer), to })) : null,
    p.left_behind.shared && !D.share.people.length ? el("p", {}, plural("plan.sharedStart", p.left_behind.shared, { n: n(p.left_behind.shared) })) : null,
    p.left_behind.shared && D.share.people.length ? el("p", {}, D.share.email ? plural("share.startEmail", D.share.people.length, { n: n(D.share.people.length) }) : plural("share.start", D.share.people.length, { n: n(D.share.people.length) })) : null,
    p.copy > TRY ? el("p", { className: "quiet" }, t("try.text", { n: TRY })) : null,
    el("p", { className: "quiet" }, t("plan.startPause"))].filter(Boolean), actions: [button(t("plan.cancel"), () => d.close()),
    p.copy > TRY ? button(t("try.start", { n: TRY }), () => { askToNotify(); d.close(); go("move", { start: true, plan: p.job, first: TRY }); }) : null, yes].filter(Boolean) });
  d.setAttribute("aria-description", name);
}

/** The plan the agent built: read only here, because its Approve card is bound to this exact plan. */
async function agentPlan(main) {
  const v = await quiet("job_view", { filter: "all", query: "", offset: 0, limit: 1 }).catch(() => null);
  if (!main.isConnected) return;
  if (!v) { main.append(head(t("nav.plan")), notice(t("plan.none"), "", button(t("plan.openScan"), () => go("inventory")))); return; }
  S.job = v;
  const items = v.groups.reduce((s, g) => s + g.items - g.skipped, 0);
  main.append(head(nameFrom(v.groups.filter(g => g.items > g.skipped).map(g => g.name), v.dest), null, null, button(t("plan.backToChat"), () => go("console"), { primary: true })),
    el("div", { className: "split" }, el("section", {}, el("h2", {}, t("plan.folders")), groupTable(v.groups, g => g.method)),
      summary(plural("plan.items", items, { n: n(items) }), [["connect.from", v.source], ["connect.to", v.dest], ["plan.id", el("code", {}, `SD-${v.id.slice(0, 6).toUpperCase()}`)]])),
    el("p", { className: "quiet small" }, t("plan.fromAgent")));
}

async function storagePlan(main, rerender, opts) {
  const wait = el("p", { role: "status", className: "quiet" }, t("plan.listing"));
  main.append(wait);
  let p, target;
  try {
    const v = await quiet("spec_save", { spec: toSpec(), save: true });
    // A new plan would forget what this copy already did, so that is the person's choice.
    const begun = built?.spec === v.hash || opts.fresh ? null : await storageStatus();
    if (begun?.done || begun?.failed) {
      main.replaceChildren(head(moveName(), null, null, button(t("storageMove.newPlan"), () => { built = null; go("plan", { focus: false, fresh: true }); }), button(t("plan.openMove"), () => go("move"), { primary: true })),
        notice(t(begun.done === begun.items ? "storageMove.finished" : "storageMove.begun", { done: n(begun.done), total: n(begun.items) })));
      return;
    }
    target = (await quiet("list_endpoints").catch(() => [])).find(e => e.name === D.destination.name);
    if (built?.spec !== v.hash) built = { spec: v.hash, plan: await quiet("objects_plan_from_spec", { hash: v.hash }) };
    p = built.plan;
  } catch (e) {
    wait.replaceWith(notice(problem(e), "error", button(t("plan.again"), rerender)));
    return;
  }
  if (!main.isConnected) return;
  const cmd = button(t("specPlan.copyCmd"), async () => { try { await navigator.clipboard.writeText(p.command); say(t("specPlan.copied")); } catch { /* the command stays selectable */ } });
  const allowed = target?.approved, allow = button(t("connect.approve"), ev => busy(ev.currentTarget, async () => { await call("endpoint_destination", { name: target.name, approved: true }); rerender(); }), { primary: true });
  main.replaceChildren(head(moveName(), null, null, button(t("plan.again"), () => { built = null; rerender(); }), p.items ? button(t("plan.startStorage"), () => confirmStorage(p, placeName(D.destination)), { primary: true, disabled: !allowed }) : null),
    allowed || !target ? "" : alertBox("pending", t(target.changed ? "storageMove.changed" : "connect.notApproved"), t(target.changed ? "storageMove.changedText" : "connect.approveText"), allow),
    el("div", { className: "split" },
      el("div", {},
        el("section", {}, el("h2", {}, t("plan.what")), el("div", { className: "plain" }, table([t("plan.folder"), `#${t("scan.items")}`, `#${t("scan.size")}`], [[{ name: p.prefix || t("draft.everything") }, { num: n(p.items) }, { num: size(p.bytes) }], ...(p.skipped ? [[t("plan.already"), { num: n(p.skipped) }, ""]] : [])], t("plan.what"))),
          p.skips.length ? el("details", { className: "stay" }, el("summary", {}, t("plan.alreadyWhich")), ...p.skips.slice(0, 20).map(([key, why]) => el("p", { className: "quiet small" }, t("specPlan.skip", { key, why })))) : null),
        el("section", {}, el("h2", {}, t("plan.route")), p.route === "streamed"
          ? facts([["plan.path", t("plan.pathStream")], ["plan.reads", size(p.source_reads)], ["plan.writes", size(p.dest_writes)], ["plan.check", size(p.verify_reads)]])
          : facts([["plan.path", t("plan.pathServer")]]), ...p.notes.map(x => el("p", { className: "quiet small" }, x))),
        options(rerender),
        el("details", { className: "stay" }, el("summary", {}, t("storageMove.terminal")), el("p", { className: "quiet small" }, t("specPlan.start")), el("pre", { className: "cmd" }, el("code", { className: "mono" }, p.command)), cmd)),
      summary(plural("plan.itemsSize", p.items, { n: n(p.items), size: size(p.bytes) }), [["connect.from", placeName(D.source)], ["connect.to", placeName(D.destination)], ["plan.originals", t("plan.originalsStay")], ["plan.id", el("code", {}, p.hash.slice(0, 12))]])));
}

export default {
  async render(main, opts = {}) {
    const rerender = () => go("plan", { focus: false });
    if (S.running) { main.append(head(t("nav.plan")), notice(t("plan.running"), "", button(t("plan.openMove"), () => go("move")))); return; }
    // The agent's plan came from the spec it saved, not from what this window chose before.
    if (opts.review === "spec") freshAccount(false);
    else if (opts.review) return agentPlan(main);
    await openDraft();
    if (!main.isConnected) return;
    if (route() === "storage") return storagePlan(main, rerender, opts);
    if (opts.review || !S.picked.size) return agentPlan(main);
    main.append(head(moveName()), el("p", { role: "status", className: "quiet" }, t("plan.checking")));
    const spec = toSpec(), large = tooMany(spec);
    let p;
    try {
      // A spec names up to 200 folders. A longer hand-made selection is planned directly.
      p = large ? await quiet("plan", { select: [...S.picked], copy: S.mode === "copy", per: S.per, ownedOnly: D.ownedOnly, filter: filtered() ? D.filter : null })
        : await quiet("plan_from_spec", { hash: (await quiet("spec_save", { spec, save: true })).hash, changes: !!opts.changes });
    } catch (e) {
      if (main.isConnected) main.replaceChildren(head(moveName()), notice(problem(e), "error", button(t("plan.chooseAgain"), () => go("inventory")), button(t("plan.again"), rerender)), large ? "" : options(rerender));
      return;
    }
    if (!main.isConnected) return;
    S.plan = p;
    const from = S.accounts.source?.email ?? "", to = S.accounts.dest?.email ?? "";
    if (!p.fits) {
      main.replaceChildren(head(moveName(), null, null, button(t("plan.again"), rerender)),
        alertBox("bad", t("plan.noSpace", { to }), t("plan.noSpaceText", { needed: p.needed, margin: p.margin, free: p.free ?? "0" }), button(t("plan.fewer"), () => go("inventory"), { primary: true })),
        groupTable(p.groups, g => methodPick(g, rerender)), el("p", { className: "quiet small" }, t("plan.noSpaceHint")));
      return;
    }
    // Every item takes at least one Swytchcode call, so a plan bigger than what is left can't finish.
    const left = await callsLeft();
    if (!main.isConnected) return;
    const short = left !== null && left < p.in_scope;
    main.replaceChildren(head(moveName(), null, null, button(t("plan.start"), () => confirmStart(p, moveName()), { primary: true })),
      short ? alertBox("pending", t("plan.calls", { need: n(p.in_scope), left: n(left) }), t("plan.callsText")) : "",
      el("div", { className: "split" },
        el("div", {},
          el("section", {}, el("div", { className: "sectionhead" }, el("h2", {}, t("plan.folders")), button(t("plan.whichLink"), compareMethods, { flat: true })), groupTable(p.groups, g => methodPick(g, rerender)),
            p.unchanged ? el("p", { className: "quiet small" }, plural("plan.unchanged", p.unchanged, { n: n(p.unchanged) })) : null, filtered() ? el("p", { className: "quiet small" }, t("filter.planned")) : null),
          keeps(p, rerender, large),
          large ? el("p", { className: "quiet small" }, t("plan.tooMany")) : options(rerender), staying(p)),
        summary(plural("plan.itemsSize", p.in_scope, { n: n(p.in_scope), size: p.needed }), [["connect.from", from], ["connect.to", to],
          ["plan.freeAfter", p.free_after ?? t("connect.noLimit")], ["plan.time", copyTime(p)],
          p.transfer ? ["plan.newOwner", plural("plan.accept", p.transfer, { n: n(p.transfer) })] : null,
          ["plan.originals", t(p.transfer ? (p.copy ? "plan.originalsMixed" : "plan.originalsOwner") : "plan.originalsStay")],
          p.excluded ? ["plan.stayTitle", n(p.excluded)] : null])));
    // The plan replaced the saved job, so nothing of an earlier move is left to show.
    S.job = { id: p.job, source: from, dest: to, groups: p.groups, progress: { done: 0, total: p.in_scope, failed: 0, waiting: 0 } };
    S.progress = null;
    S.trying = undefined;
    refreshChrome();
  },
};

/** One thing to know first: a dot, a sentence, one line of detail and at most one action. */
export function alertBox(kind, title, text, ...actions) {
  return el("div", { className: `notice ${kind === "bad" ? "error" : ""}` }, el("div", { className: `state ${kind} grow` }, el("span", { className: "dot", ariaHidden: "true" }), el("div", {}, el("strong", {}, title), text ? el("br") : null, text ? el("span", { className: "quiet" }, text) : null)), ...actions);
}
