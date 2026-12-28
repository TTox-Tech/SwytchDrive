// Which files go: by date, type and size. It becomes part of the saved spec, so the chat and the
// command line leave out the same files (F-208).
import { el, button, dialog, quiet, n } from "../ui.js";
import { S } from "../state.js";
import { D, filtered } from "../movedraft.js";
import { problem } from "../problem.js";
import { t, plural } from "../strings.js";

const TYPES = ["documents", "photos", "video", "audio", "archives", "other"];
const SIZES = [0, 10, 100, 500, 1000, 5000, 10000];  // MB

export function whichFiles(rerender) {
  const f = D.filter;
  const day = (key, label) => { const i = el("input", { type: "date", value: f[key] ?? "" }); return [el("label", { className: "field" }, el("span", {}, t(label)), i), i]; };
  const [afterBox, after] = day("after", "filter.after"), [beforeBox, before] = day("before", "filter.before");
  const boxes = TYPES.map(k => el("input", { type: "checkbox", value: k, checked: !f.types || f.types.includes(k) }));
  const now = f.max_bytes ? f.max_bytes / 1e6 : 0, sizes = SIZES.includes(now) ? SIZES : [...SIZES, now].sort((a, b) => a - b);
  const max = el("select", {}, ...sizes.map(v => el("option", { value: String(v), selected: v === now }, !v ? t("hours.noLimit") : v < 1000 ? `${v} MB` : `${v / 1000} GB`)));
  const count = el("p", { role: "status" });
  const read = () => {
    const types = boxes.filter(b => b.checked).map(b => b.value);
    return { ...(after.value ? { after: after.value } : {}), ...(before.value ? { before: before.value } : {}), ...(types.length < TYPES.length ? { types } : {}), ...(Number(max.value) ? { max_bytes: Number(max.value) * 1e6 } : {}) };
  };
  let turn = 0;
  const check = async () => {
    const mine = ++turn, want = read();
    let text, ok = false;
    if (want.types?.length === 0) text = t("filter.noType");
    else if (want.after && want.before && want.after >= want.before) text = t("filter.order");
    else {
      try {
        const m = await quiet("filter_count", { select: [...S.picked], filter: want });
        text = plural("filter.count", m.items, { n: n(m.items), size: m.size, of: n(m.of) });
        ok = m.items > 0;
      } catch (e) { text = problem(e); }
    }
    if (mine !== turn) return;  // a newer choice is being counted
    count.replaceChildren(text);
    save.disabled = !ok;
  };
  const close = value => { D.filter = value; S.plan = null; d.close(); rerender(); };
  const save = button(t("filter.use"), () => close(read()), { primary: true, disabled: true });
  const types = el("div", { role: "group", ariaLabel: t("filter.types") }, el("span", { className: "quiet small" }, t("filter.types")), el("div", { className: "row checks" }, ...boxes.map(b => el("label", { className: "row tight" }, b, el("span", {}, t(`filter.type.${b.value}`))))));
  const d = dialog({ title: t("filter.title"), body: [el("div", { className: "twocol" }, afterBox, beforeBox), types, el("label", { className: "field" }, el("span", {}, t("filter.max")), max), count],
    actions: [filtered() ? button(t("hours.clear"), () => close({}), { flat: true }) : null, button(t("plan.cancel"), () => d.close()), save].filter(Boolean) });
  for (const x of [after, before, max, ...boxes]) x.addEventListener("change", check);
  check();
}
