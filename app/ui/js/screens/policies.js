// Policies: the person's own rules, the Swytchcode policy every call goes through, and what changed.
import { el, button, chip, quiet, busy, head, notice, table, toggle, dialog, confirm, say, when } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { appliesTo, sameName, sameRule, turnOn, turnOff } from "../rules.js";
import { alertBox } from "./plan.js";
import { t } from "../strings.js";

const load = () => quiet("studio_library").catch(() => null);
const link = (label, onclick) => el("button", { type: "button", className: "link rowname", onclick }, label);
const newRule = primary => button(t("rules.new"), () => go("rule", { rule: null }), { primary });

const TEMPLATES = { contracts: { folder: "Legal", type: "PDF", action: "Any", effect: "Review" }, finance: { folder: "Finance", type: "Any", action: "Any", effect: "Review" },
  owner: { folder: "", type: "Any", action: "Transfer", effect: "Review" }, folder: { folder: "Private", type: "Any", action: "Any", effect: "Block" } };
function templates() {
  const d = dialog({ title: t("rules.template"), body: el("ul", { className: "lines" }, ...Object.entries(TEMPLATES).map(([id, rule]) => el("li", {}, el("div", {},
    link(t(`template.${id}`), () => { d.close(); go("rule", { rule: { name: t(`template.${id}`), ...rule } }); }), el("br"), el("small", {}, t(`template.${id}Text`)))))),
  actions: [button(t("page.cancel"), () => d.close())] });
}

export const rules = {
  async render(main) {
    const library = await load();
    if (!main.isConnected) return;
    if (!library) { main.append(head(t("nav.rules")), notice(t("rules.locked"), "error", button(t("connect.retry"), () => go("rules")))); return; }
    // A saved rule that is not on is listed too, in its newest version.
    const off = [];
    for (const r of library.versions) if (![...library.active, ...off].some(x => sameName(x, r))) off.push(r);
    const template = button(t("rules.template"), templates), again = () => go("rules", { focus: false });
    if (!library.active.length && !off.length) {
      main.append(head(t("nav.rules"), null, null, newRule(true)), el("div", { className: "blank" }, el("h2", {}, t("rules.none")), el("p", { className: "quiet" }, t("rules.noneText")), el("div", {}, template)));
      return;
    }
    const row = (r, on) => [link(r.name, () => go("rule", { rule: r, on })), { note: appliesTo(r) }, { note: t(`effect.${r.effect}`) },
      toggle(t("rules.switch", { name: r.name }), on, async () => {
        // The question decides. Until it is answered yes, the switch shows what is true.
        (on ? turnOff : turnOn)(r, library, again);
        throw null;
      }, { disabled: S.running })];
    main.append(head(t("nav.rules"), null, null, button(t("nav.try"), () => go("try")), template, newRule(true)),
      el("div", { className: "plain" }, table([t("rules.rule"), t("rules.appliesTo"), t("rules.decision"), t("rules.isOn")], [...library.active.map(r => row(r, true)), ...off.map(r => row(r, false))], t("nav.rules"))),
      el("p", { className: "quiet small" }, t(S.running ? "rules.running" : "rules.stricter")));
  },
};

const PACK = { ALLOW: "ok", BLOCK: "bad", "REQUIRES APPROVAL": "pending" };
export const policy = {
  async render(main, opts = {}) {
    if (opts.check) return safety(main);
    const pack = await quiet("rules").catch(() => []);
    if (!main.isConnected) return;
    const state = el("div", { role: "status" });
    const check = async () => {
      state.replaceChildren(alertBox("quiet", t("policy.checking"), t("policy.always")));
      let kind = "ok", title = "policy.same", text = "policy.always";
      // The check needs the writer lock, which a running move holds.
      if (S.running) [kind, title, text] = ["quiet", "policy.later", "policy.laterText"];
      else try { await quiet("studio_validate"); } catch (e) {
        [kind, title, text] = /^CLI rules differ/.test(e) ? ["bad", "policy.differs", "policy.differsText"] : ["pending", "policy.unknown", "policy.unknownText"];
      }
      state.replaceChildren(alertBox(kind, t(title), t(text), ...(title === "policy.differs" ? [button(t("setup.rulesUse"), restore)] : []), button(t("accounts.again"), ev => busy(ev.currentTarget, check), { disabled: S.running })));
    };
    // Never replaced silently: the person asks for it, and the old one is kept (F-77).
    const restore = () => confirm({ title: t("policy.restoreAsk"), text: t("policy.restoreText"), note: t("policy.restoreNote"), yes: t("policy.restoreYes"), run: async () => {
      try { await quiet("replace_policy_pack"); } catch { throw t("policy.restoreFailed"); }
      say(t("policy.restored"));
      go("policy", { focus: false });
    } });
    const rank = r => ["ALLOW", "REQUIRES APPROVAL", "BLOCK"].indexOf(r.effect) >>> 0;
    const rows = [...pack].sort((a, b) => rank(a) - rank(b)).map(r => [el("span", { title: r.text || r.id }, packText(r)),
      { note: t(r.targets.every(x => x.startsWith("gmail")) ? "connect.gmail" : "policy.drive") }, chip(PACK[r.effect] ?? "quiet", packDecision(r.effect))]);
    main.append(head(t("nav.policy"), null, null, button(t("nav.security"), () => go("policy", { check: true }))), state,
      rows.length ? el("div", { className: "plain" }, table([t("policy.action"), t("policy.where"), t("rules.decision")], rows, t("nav.policy"))) : notice(t("policy.missing"), "error"),
      el("p", { className: "quiet small" }, t("policy.change")));
    await check();
  },
};
const packText = r => { const key = r.id.replaceAll("-", "_"), text = t(`pack.${key}`); return text === `pack.${key}` ? r.text || r.id : text; };
const packDecision = effect => ({ ALLOW: t("policy.allowed"), BLOCK: t("policy.blocked"), "REQUIRES APPROVAL": t("policy.needsYou"), MODIFY: t("policy.changed"), REDACT: t("policy.hidden"), "RATE LIMITED": t("policy.slowed") })[effect] ?? effect;

/** Reads only: the installed policy, both accounts, open write lists and the agent's limits. */
async function safety(main) {
  const again = button(t("accounts.again"), () => go("policy", { check: true }));
  const box = el("div", { className: "plain", role: "status" }, el("p", { className: "quiet" }, t("policy.checking")));
  main.append(head(t("nav.policy"), null, null, again), el("div", { className: "sectionhead" }, el("h2", {}, t("nav.security")), button(t("policy.back"), () => go("policy"), { flat: true })), box, el("p", { className: "quiet small" }, t("safety.note")));
  again.disabled = true;
  const pass = q => q.then(v => [true, v], () => [false]);
  const no = S.running;
  // One after the other: both take the writer lock.
  const [same] = no ? [null] : await pass(quiet("studio_validate"));
  const [drive, report] = no ? [null] : await pass(quiet("drive_preflight"));
  const agent = S.assistant === "hermes" ? await quiet("hermes_status").catch(() => null) : null;
  if (!main.isConnected) return;
  const { source: a, dest: b } = S.accounts;
  const mark = ok => ok === null ? chip("pending", t("safety.later")) : ok ? chip("ok", t("safety.passed")) : chip("bad", t("safety.failed"));
  const free = report?.destination_free;
  const rows = [
    ["safety.policy", t(same === null ? "policy.laterText" : same ? "safety.policyOk" : "safety.policyBad"), mark(same)],
    ["safety.drive", drive === null ? t("policy.laterText") : drive ? [t("safety.driveOk"), free == null ? "" : t("safety.free", { n: (free / 2 ** 30).toFixed(1) })].join(" ") : t(a && b ? "safety.driveBad" : "safety.driveMissing"), mark(drive)],
    ...(agent?.running ? [["safety.agent", agent.sandbox?.state === "sandboxed" ? t("agent.limitsOk") : t("agent.limitsOpen", { why: agent.sandbox?.why ?? t("agent.notStartedHere") }), agent.sandbox?.state === "sandboxed" ? mark(true) : chip("pending", t("safety.look"))]] : []),
    ["safety.workspace", t("safety.workspaceText"), chip("pending", t("safety.inSwytchcode"))],
  ];
  box.replaceChildren(table([t("safety.check"), t("safety.found"), t("safety.result")], rows.map(([k, found, result]) => [t(k), { note: found }, result]), t("nav.security")));
  again.disabled = false;
}

/** What a change did, next to the version of the same rule before it. */
function changeText(c, before) {
  const parts = before && !sameRule(c.rule, before) ? ["folder", "type", "action", "effect"].filter(k => c.rule[k] !== before[k]).map(k => t("history.field", { field: t(`history.${k}`), from: shown(k, before[k]), to: shown(k, c.rule[k]) })) : [];
  return [t(`history.did.${c.operation}`), ...parts].join(". ");
}
const shown = (k, v) => k === "folder" ? v || t("rules.everyFolder") : k === "effect" ? t(`effect.${v}`) : t(`field.${k}.${v}`);

export const history = {
  async render(main) {
    const library = await load();
    if (!main.isConnected) return;
    const changes = library?.changes ?? [], known = new Set(changes.map(c => JSON.stringify(c.rule)));
    // Versions saved before the history kept times.
    const old = (library?.versions ?? []).filter(r => !known.has(JSON.stringify(r)));
    const open = r => button(t("history.open"), () => go("rule", { rule: r, on: library.active.some(x => sameRule(x, r)) }), { flat: true });
    const rows = [...changes.map((c, i) => [when(c.at), c.rule.name, { note: changeText(c, changes.slice(i + 1).find(x => sameName(x.rule, c.rule))?.rule) }, open(c.rule)]),
      ...old.map(r => ["", r.name, { note: t("history.earlier") }, open(r)])];
    main.append(head(t("nav.history"), null, null, newRule(false)), !library ? notice(t("rules.locked"), "error")
      : rows.length ? el("div", { className: "plain" }, table([t("history.when"), t("rules.rule"), t("history.change"), t("history.version")], rows, t("nav.history")))
        : el("div", { className: "blank" }, el("h2", {}, t("history.none")), el("p", { className: "quiet" }, t("history.noneText"))));
  },
};
