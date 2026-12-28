// One rule: a short form on the left, what it would do to the last scan on the right. Nothing takes
// effect until it is turned on. "Try your rules" runs the rules that are on over six made-up files.
import { el, button, chip, quiet, busy, subhead, table, notice, dialog, confirm, say, n } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { FIELDS, blankRule, validRule, sameName, sameRule, decide, saveRule, forgetRule, turnOn, turnOff } from "../rules.js";
import { movable } from "../movedraft.js";
import { splitPath } from "./move.js";
import { showProblem } from "../problem.js";
import { t, plural } from "../strings.js";

const back = () => go("rules");
const EFFECT = { Review: "pending", Block: "bad" };
let draft = blankRule(), original = null;  // what the form holds, and the rule that is on, if this edits one

export const rule = {
  async render(main, opts = {}) {
    if ("rule" in opts) { draft = { ...(opts.rule ?? blankRule()) }; original = opts.on ? { ...opts.rule } : null; }
    const library = await quiet("studio_library").catch(() => null);
    if (!main.isConnected) return;
    const error = el("p", { role: "alert", className: "small bad" });
    const effect = el("div", { role: "status" });
    let checks = 0, timer, matches = null;
    const preview = async () => {
      const mine = ++checks, select = S.picked.size ? [...S.picked] : (S.scan?.top ?? []).filter(movable).map(x => x.id);
      matches = null;
      if (!select.length) { effect.replaceChildren(el("p", { className: "quiet" }, t("rule.noScan")), button(t("rule.openScan"), () => go("inventory"))); return; }
      const now = { ...draft, name: draft.name.trim() || t("rule.untitled") };
      const r = await quiet("studio_preview", { rule: now, select, copy: S.mode === "copy", per: S.per }).catch(() => null);
      if (mine !== checks || !effect.isConnected) return;
      if (!r) { effect.replaceChildren(notice(t("rule.noPreview"), "warn")); return; }
      matches = plural("rule.matches", r.held, { n: n(r.held) });
      const stat = (key, v) => el("div", {}, el("span", { className: "label" }, t(key)), el("strong", {}, n(v)));
      effect.replaceChildren(el("p", { className: "quiet" }, t(S.picked.size ? "rule.checkedPicked" : "rule.checkedAll")),
        el("div", { className: "figures" }, stat("rule.before", r.before), stat("rule.held", r.held), stat("rule.after", r.after)),
        r.sample.length ? el("div", { className: "plain" }, table([t("scan.name"), t("move.folder"), t("rules.decision")], r.sample.map(([path]) => { const [file, folder] = splitPath(path); return [{ name: file }, { note: folder }, chip(EFFECT[now.effect], t(`effect.${now.effect}`))]; }), t("rule.wouldDo"))) : el("p", { className: "quiet" }, t("rule.nothing")),
        r.held > r.sample.length ? el("p", { className: "quiet small" }, t("rule.first", { n: n(r.sample.length) })) : "");
    };
    const changed = () => { clearTimeout(timer); timer = setTimeout(preview, 300); };
    const input = (key, props) => el("input", { type: "text", maxLength: 80, autocomplete: "off", value: draft[key], oninput: e => { draft[key] = e.target.value; if (key === "name") error.textContent = ""; else changed(); }, ...props });
    const pick = key => el("select", { onchange: e => { draft[key] = e.target.value; changed(); } }, ...FIELDS[key].map(v => el("option", { value: v, selected: v === draft[key] }, t(key === "effect" ? `effect.${v}` : `field.${key}.${v}`))));
    const field = (key, control, hint) => el("label", { className: "field" }, el("span", {}, t(key)), control, hint ? el("small", {}, t(hint)) : null);
    const redraw = () => go("rule", { focus: false });

    const ready = async run => {
      const now = { ...draft, name: draft.name.trim(), folder: draft.folder.trim() };
      if (!validRule(now)) { error.textContent = t("rule.nameFirst"); name.focus(); return; }
      if (library.active.some(r => sameName(r, now) && !(original && sameRule(r, original)))) { error.textContent = t("rule.nameTaken"); name.focus(); return; }
      try { await run(now); } catch (e) { showProblem(error, e); }
    };
    const save = button(t("rule.saveDraft"), ev => busy(ev.currentTarget, () => ready(async now => { await saveRule(now, library); say(t(original ? "rule.savedOn" : "rule.saved")); back(); })), { disabled: !library });
    const on = button(t(original ? "rule.saveChanges" : "rule.saveOn"), () => ready(now => { turnOn(now, library, back, { replaces: original, matches }); }), { primary: true, disabled: !library || S.running });
    const name = input("name");
    // Hermes or OpenClaw turns a sentence into the five fields. It never saves or turns anything on.
    const words = el("input", { type: "text", maxLength: 2000, placeholder: t("rule.describeHint"), ariaLabel: t("rule.describe") });
    const fill = button(t("rule.fill"), ev => busy(ev.currentTarget, async () => {
      if (!words.value.trim()) { words.focus(); return; }
      let got = null;
      try { got = await quiet("studio_suggest", { which: S.assistant, instruction: words.value }); } catch { /* said below */ }
      if (!main.isConnected) return;
      if (!validRule(got)) { error.textContent = t("rule.noDraft"); return; }
      draft = { ...got };
      redraw();
    }));
    main.append(subhead(t("place.policies"), back, draft.name.trim() || t("rules.new"), null, button(t("rule.json"), () => asJson(redraw), { flat: true }), save, on),
      el("div", { className: "split ruleform" }, el("div", { className: "field" }, field("accounts.name", name), field("rule.folder", input("folder"), "rule.folderHint"), field("rule.type", pick("type")), field("rules.appliesTo", pick("action")), field("rules.decision", pick("effect")), error,
        S.assistant === "none" ? null : el("div", { className: "field more" }, el("span", {}, t("rule.describe")), el("div", { className: "inline" }, words, fill)),
        original ? el("div", {}, button(t("rules.off"), () => turnOff(original, library, back), { disabled: S.running }))
          : library?.versions.some(r => sameName(r, draft)) ? el("div", {}, button(t("accounts.remove"), () => confirm({ title: t("rule.removeAsk", { name: draft.name }), text: t("rule.removeText"), yes: t("accounts.remove"), run: async () => { await forgetRule(draft, library); back(); } }))) : null),
      el("section", { ariaLabel: t("rule.wouldDo") }, el("h2", {}, t("rule.wouldDo")), effect)));
    if (!library) error.textContent = t("rules.locked");
    await preview();
  },
};

function asJson(done) {
  const text = el("textarea", { rows: 9, spellcheck: false, maxLength: 4096, ariaLabel: t("rule.json"), className: "mono" });
  text.value = JSON.stringify(draft, null, 2);
  const out = el("p", { role: "status", className: "small bad" });
  const copy = button(t("specPlan.copy"), async () => { text.select(); try { await navigator.clipboard.writeText(text.value); out.textContent = ""; say(t("rule.copied")); } catch { out.textContent = t("rule.copyByHand"); } });
  const d = dialog({ title: t("rule.json"), body: [text, el("p", { className: "quiet small" }, t("rule.jsonHint")), out], actions: [button(t("page.cancel"), () => d.close()), copy, button(t("rule.useThis"), () => {
    let v = null;
    try { v = JSON.parse(text.value); } catch { /* said below */ }
    if (!validRule(v)) { out.textContent = t("rule.badJson"); return; }
    draft = { ...v };
    d.close();
    done();
  }, { primary: true })] });
}

const SAMPLES = [["Finance/Tax", "Return.pdf"], ["Finance", "Budget.xlsx"], ["Photos/Private", "Portrait.jpg"], ["Photos/Travel", "Beach.jpg"], ["Projects/Legal", "Contract.docx"], ["Projects/Media", "Preview.mp4"]];
let actions = SAMPLES.map(() => "Copy");
/** Made-up files only. Nothing here reaches a scan, a plan or an account. */
export const tryRules = {
  async render(main) {
    const library = await quiet("studio_library").catch(() => null);
    if (!main.isConnected) return;
    const again = () => go("try", { focus: false });
    const rows = SAMPLES.map(([folder, file], i) => {
      const effect = decide(library?.active ?? [], { folder, name: file, action: actions[i] });
      return [file, { note: folder.replaceAll("/", " / ") }, el("select", { ariaLabel: t("try.actionFor", { name: file }), onchange: e => { actions[i] = e.target.value; again(); } }, ...["Copy", "Transfer"].map(v => el("option", { value: v, selected: v === actions[i] }, t(`try.${v}`)))),
        effect ? chip(EFFECT[effect], t(`effect.${effect}`)) : chip("ok", t(`try.done.${actions[i]}`))];
    });
    main.append(subhead(t("place.policies"), back, t("nav.try"), t("try.note"), button(t("try.reset"), () => { actions = SAMPLES.map(() => "Copy"); again(); })),
      library?.active.length ? "" : notice(t(library ? "try.noRules" : "rules.locked")),
      el("div", { className: "plain" }, table([t("scan.name"), t("move.folder"), t("policy.action"), t("rules.decision")], rows, t("nav.try"))));
  },
};
