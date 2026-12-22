// Saved pairs: two Google addresses that belong together. A pair never holds a sign-in.
import { el, button, quiet, busy, head, table, notice, dialog, say } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { addAccount } from "../addaccount.js";
import { t } from "../strings.js";

const EMAIL = /^[^@\s]+@[^@\s]+$/;
const same = (a, b) => a?.toLowerCase() === b?.toLowerCase();

/** Sign in whatever is missing or different, one side at a time, then open Connect. */
function use(pair) {
  const side = ["source", "dest"].find(s => !same(S.accounts[s]?.email, pair[s]));
  if (!side) { say(t("pairs.ready")); return go("connect"); }
  addAccount({ side, email: pair[side], done: () => use(pair) });
}

export default {
  async render(main) {
    const book = await quiet("drive_pairs").catch(() => null);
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
        try { await save(at, next()); d.close(); } catch (e) { out.textContent = String(e); }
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
    const cells = ([pair, i], ...last) => [last[0], { note: pair.source }, { note: pair.dest }, last[1]];
    const heads = [t("accounts.name"), t("connect.from"), t("connect.to"), ""];
    main.append(head(t("nav.pairs"), null, null, button(t("pairs.new"), blank, { primary: true })));
    const live = list(false), old = list(true);
    if (!live.length) main.append(el("div", { className: "blank" }, el("h2", {}, t("pairs.none")), el("p", { className: "quiet" }, t("pairs.noneText"))));
    else main.append(el("div", { className: "plain" }, table(heads, live.map(x => cells(x, el("button", { type: "button", className: "link rowname", onclick: () => edit(x[1], x[0]) }, x[0].name),
      button(t("pairs.use"), () => use(x[0])))), t("nav.pairs"))), el("p", { className: "quiet small" }, t("pairs.note")));
    if (old.length) main.append(el("details", { className: "stay" }, el("summary", {}, t("pairs.archived")), el("div", { className: "plain" }, table(heads, old.map(x => cells(x, x[0].name,
      button(t("pairs.restore"), ev => busy(ev.currentTarget, () => save(x[1], { ...x[0], archived: false }).catch(e => say(String(e), true)))))), t("pairs.archived")))));
  },
};
