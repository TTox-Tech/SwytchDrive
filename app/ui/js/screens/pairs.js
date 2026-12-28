// Saved pairs: two Google addresses that belong together. A pair never holds a sign-in. With more
// than one, they move one after another, each with its own plan and its own start (F-213).
import { el, button, chip, quiet, busy, head, table, notice, dialog, say, n } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { addAccount } from "../addaccount.js";
import { freshAccount } from "../movedraft.js";
import { problem, showProblem } from "../problem.js";
import { t } from "../strings.js";

const EMAIL = /^[^@\s]+@[^@\s]+$/;
const same = (a, b) => a?.toLowerCase() === b?.toLowerCase();

/** Sign in whatever is missing or different, one side at a time, then open Connect. */
function use(pair, ready = () => { say(t("pairs.ready")); go("connect"); }) {
  const side = ["source", "dest"].find(s => !same(S.accounts[s]?.email, pair[s]));
  if (!side) return ready();
  addAccount({ side, email: pair[side], done: () => use(pair, ready) });
}

/** Go on with one account of the list: sign in, then open the step it is at. */
function goOn(pair, state) {
  use(pair, () => {
    if (state === "planned") return go("plan");
    if (state === "partly") return go("move");
    if (state === "copied" || state === "problem") return go("verify");
    freshAccount();
    go("inventory", { rescan: "fresh" });
  });
}

const KIND = { verified: "ok", problem: "bad", waiting: "quiet", planned: "pending", partly: "pending", copied: "pending" };
function status(pair, line) {
  if (S.running && S.progress?.total && same(S.accounts.source?.email, pair.source) && same(S.accounts.dest?.email, pair.dest)) return chip("pending", t("pairs.copying", { p: Math.floor(S.progress.done / S.progress.total * 100) }));
  return chip(KIND[line.state], t(`pairs.is.${line.state}`));
}

/** What the file held. Wrong lines are named, so the file can be corrected and added again. */
function added(r) {
  if (!r.wrong.length) return say(t("pairs.added", { n: n(r.added), already: n(r.already) }));
  const d = dialog({ title: t("pairs.wrong"), body: [el("p", {}, t("pairs.wrongText", { n: n(r.added) })), el("div", { className: "plain" }, table([`#${t("pairs.line")}`, t("pairs.text"), t("plan.reason")], r.wrong.slice(0, 100).map(w => [{ num: w.line }, { name: w.text }, { note: w.why }]), t("pairs.wrong")))],
    actions: [button(t("plan.done"), () => d.close(), { primary: true })] });
  d.classList.add("roomy");
}
function fromCsv() {
  const file = el("input", { type: "file", accept: ".csv,text/csv,text/plain", ariaLabel: t("pairs.csv") }), out = el("p", { role: "status", className: "small bad" });
  const add = button(t("pairs.addFile"), ev => busy(ev.currentTarget, async () => {
    try {
      const r = await quiet("add_drive_pairs", { text: await file.files[0].text() });
      d.close();
      await go("pairs", { focus: false });
      added(r);
    } catch (e) { showProblem(out, e); }
  }), { primary: true, disabled: true });
  file.onchange = () => { add.disabled = !file.files.length; };
  const d = dialog({ title: t("pairs.csv"), body: [el("p", {}, t("pairs.csvText")), el("pre", { className: "cmd" }, el("code", {}, "asha@old.example,asha@new.example\nravi@old.example,ravi@new.example,Ravi")), file, out],
    actions: [button(t("connect.cancel"), () => d.close()), add] });
}

export default {
  async render(main) {
    const [book, progress] = await Promise.all([quiet("drive_pairs"), quiet("pair_progress")]).catch(() => []);
    if (!main.isConnected) return;
    if (!book) { main.append(head(t("nav.pairs")), notice(t("pairs.failed"), "error")); return; }
    const save = (index, pair) => quiet("save_drive_pair", { workspaceName: book.workspace, revision: book.revision, index, pair })
      .then(() => go("pairs", { focus: false }), () => { throw t("pairs.notSaved"); });

    const edit = (index, pair) => {
      const field = (key, value, props) => { const input = el("input", { value, autocomplete: "off", ...props }); return [input, el("label", { className: "field" }, el("span", {}, t(key)), input)]; };
      const [name, nameRow] = field("accounts.name", pair.name, { maxLength: 64 });
      const [from, fromRow] = field("connect.from", pair.source, { type: "email", maxLength: 254 });
      const [to, toRow] = field("connect.to", pair.dest, { type: "email", maxLength: 254 });
      const out = el("p", { role: "status", className: "small bad" });
      const store = (next, at = index) => async ev => busy(ev.currentTarget, async () => {
        try { await save(at, next()); d.close(); } catch (e) { showProblem(out, e); }
      });
      const typed = () => {
        const next = { name: name.value.trim(), source: from.value.trim(), dest: to.value.trim(), archived: false };
        if (!next.name || book.pairs.some((p, i) => i !== index && same(p.name, next.name))) throw t("pairs.badName");
        if (!EMAIL.test(next.source) || !EMAIL.test(next.dest) || same(next.source, next.dest)) throw t("pairs.badEmails");
        return next;
      };
      const d = dialog({ title: index === null ? t("pairs.new") : pair.name, body: [nameRow, fromRow, toRow, out], actions: [button(t("connect.cancel"), () => d.close()),
        ...(index === null ? [] : [button(t("pairs.archive"), store(() => ({ ...pair, archived: true })), { flat: true }), button(t("pairs.duplicate"), () => edit(null, { ...pair, name: "" }), { flat: true })]),
        button(t("pairs.save"), store(typed), { primary: true })] });
      name.focus();
    };
    const blank = () => edit(null, { name: "", source: S.accounts.source?.email ?? "", dest: S.accounts.dest?.email ?? "" });
    const list = archived => book.pairs.map((pair, i) => [pair, i]).filter(([p]) => !!p.archived === archived);
    const live = list(false), old = list(true), at = new Map(progress.lines.map(l => [l.index, l]));
    // The list says who is next: the first account that is not verified yet.
    const next = live.length > 1 ? live.find(([, i]) => at.get(i)?.state !== "verified") : null, done = live.filter(([, i]) => at.get(i)?.state === "verified").length;
    main.append(head(t("nav.pairs"), null, null, button(t("pairs.csv"), fromCsv), button(t("pairs.new"), blank, { primary: !next }),
      next ? button(t("pairs.next", { who: next[0].source }), () => goOn(next[0], at.get(next[1])?.state), { primary: true, disabled: S.running }) : null));
    if (live.length > 1) main.append(el("div", { className: "figures spaced" }, ...[["pairs.accounts", n(live.length)], ["pairs.finished", n(done)], ["scan.items", n(progress.items)], ["scan.size", progress.size]]
      .map(([k, v]) => el("div", {}, el("span", { className: "label" }, t(k)), el("strong", {}, v)))));
    // A pair without a name of its own is listed by its address, once.
    const named = live.some(([p]) => p.name !== p.source);
    if (!live.length) main.append(el("div", { className: "blank" }, el("h2", {}, t("pairs.none")), el("p", { className: "quiet" }, t("pairs.noneText"))));
    else main.append(el("div", { className: "plain" }, table([...(named ? [t("accounts.name")] : []), t("connect.from"), t("connect.to"), `#${t("scan.items")}`, t("pairs.status"), ""], live.map(([p, i]) => {
      const line = at.get(i) ?? { state: "waiting" }, open = label => el("button", { type: "button", className: "link rowname", onclick: () => edit(i, p) }, label);
      return [...(named ? [open(p.name), { note: p.source }] : [open(p.source)]), { note: p.dest }, { num: line.items == null ? "" : n(line.items) }, status(p, line), button(t("pairs.use"), () => use(p), { disabled: S.running })];
    }), t("nav.pairs"))), el("p", { className: "quiet small" }, live.length > 1 ? t("pairs.many") : t("pairs.note")));
    const cells = ([pair], ...last) => [last[0], { note: pair.source }, { note: pair.dest }, last[1]], heads = [t("accounts.name"), t("connect.from"), t("connect.to"), ""];
    if (old.length) main.append(el("details", { className: "stay" }, el("summary", {}, t("pairs.archived")), el("div", { className: "plain" }, table(heads, old.map(x => cells(x, x[0].name,
      button(t("pairs.restore"), ev => busy(ev.currentTarget, () => save(x[1], { ...x[0], archived: false }).catch(e => say(problem(e), true)))))), t("pairs.archived")))));
  },
};
