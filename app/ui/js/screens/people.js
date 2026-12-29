// Who can open the originals today, and who gets the same access to the copies (F-212). The choice
// goes into the saved spec; access is given after the copies are made.
import { el, button, quiet, head, notice, table, n } from "../ui.js";
import { go } from "../app.js";
import { D, moveName, openDraft } from "../movedraft.js";
import { problem } from "../problem.js";
import { t } from "../strings.js";

const MOST = 200;
const name = p => p.reach === "link" ? t("share.link") : p.reach === "domain" ? t("share.domain", { who: p.who }) : p.who;

export default {
  async render(main) {
    await openDraft();
    if (!main.isConnected) return;
    const back = button(t("share.back"), () => go("plan")), wait = el("p", { role: "status", className: "quiet" }, t("share.reading"));
    main.append(head(moveName(), null, null, back), wait);
    let rows;
    try { rows = await quiet("share_people"); } catch (e) {
      if (main.isConnected) wait.replaceWith(notice(problem(e), "error", button(t("plan.again"), () => go("people"))));
      return;
    }
    if (!main.isConnected) return;
    if (!rows.length) { wait.replaceWith(notice(t("share.none"))); return; }
    const picked = new Set(D.share.people), can = p => p.reach === "person" || p.reach === "group";
    const mail = el("input", { type: "checkbox", checked: D.share.email }), out = el("p", { role: "status", className: "small bad" });
    const mailRow = el("label", { className: "row tight" }, mail, el("span", {}, t("share.email")));
    const changed = () => { mailRow.hidden = !picked.size; out.textContent = picked.size > MOST ? t("share.many", { n: n(MOST) }) : ""; add.disabled = picked.size > MOST; };
    const pick = p => {
      const s = el("select", { ariaLabel: t("share.for", { who: name(p) }), disabled: !can(p) }, can(p) ? el("option", { value: "yes", selected: picked.has(p.who) }, p.who) : null, el("option", { value: "", selected: !can(p) || !picked.has(p.who) }, t("share.not")));
      s.onchange = () => { if (s.value) picked.add(p.who); else picked.delete(p.who); changed(); };
      return s;
    };
    const add = button(t("share.add"), () => {
      // Someone who has no file in this plan any more is dropped with the new choice.
      const people = rows.filter(p => can(p) && picked.has(p.who)).map(p => p.who);
      D.share = { people, email: people.length > 0 && mail.checked };
      go("plan");
    }, { primary: true });
    main.replaceChildren(head(moveName(), null, null, back, add),
      el("section", {}, el("h2", {}, t("share.title")), el("p", { className: "quiet" }, t("share.text")),
        el("div", { className: "plain people" }, table([t("share.person"), `#${t("share.files")}`, t("share.access"), t("share.new")],
          rows.map(p => [{ name: name(p) }, { num: n(p.files) }, { note: p.from === p.to ? t(`share.${p.to}`) : t("share.mixed") }, pick(p)]), t("share.title"))),
        rows.some(p => !can(p)) ? el("p", { className: "quiet small" }, t("share.public")) : null, mailRow, out));
    changed();
  },
};
