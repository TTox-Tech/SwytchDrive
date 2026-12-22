// 2. Scan: read-only. Choosing here changes nothing in the account, only what the plan will cover.
import { el, button, chip, call, quiet, head, notice, icon, dialog, n } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { D, filtered, forgetName, openDraft, moveName, movable, rereadDraft, route } from "../movedraft.js";
import { whichFiles } from "./filters.js";
import { t, plural } from "../strings.js";

const open = new Set();          // folders expanded in this window
const kids = new Map();          // folder id -> child nodes
let query = "", show = "all", scannedAt = null;
let undo, last, saved = [];
const HELD = ["review", "exclude"];
const blocked = x => !movable(x);
const SHOWN = { all: () => true, ready: x => !blocked(x), others: x => !!x.reason || !!x.restricted };
const matches = x => x.name.toLowerCase().includes(query) && SHOWN[show](x);

function change(edit, render) {
  forgetName();
  undo = { mode: S.mode, scan: S.scan, picked: new Set(S.picked), per: { ...S.per } };
  edit();
  const keep = new Set(S.picked);
  for (const parent of keep) for (const child of kids.get(parent) ?? []) keep.add(child.id);
  for (const id of Object.keys(S.per)) if (!keep.has(id)) delete S.per[id];
  S.plan = null;
  render();
}

// A selected ancestor covers its descendants. Drop redundant selections.
function select(node, checked) {
  if (!checked) return S.picked.delete(node.id);
  const queue = [node], seen = new Set();
  while (queue.length) {
    const at = queue.pop();
    if (seen.has(at.id)) continue;
    seen.add(at.id);
    for (const child of kids.get(at.id) ?? []) { S.picked.delete(child.id); queue.push(child); }
  }
  S.picked.add(node.id);
}

function savedSelections(render) {
  if (saved.length && saved[0].scan !== S.scan) saved = [];
  const list = el("ul", { className: "lines" });
  const draw = () => list.replaceChildren(...(saved.length ? saved.map((x, i) => el("li", {},
    el("div", {}, el("strong", {}, x.name), el("br"), el("small", {}, plural("scan.savedLine", x.picked.size, { n: n(x.picked.size), at: x.at }))),
    button(t("scan.use"), () => { d.close(); change(() => { S.picked = new Set(x.picked); S.per = { ...x.per }; S.mode = x.mode; }, render); }),
    button(t("scan.delete"), () => { saved.splice(i, 1); draw(); }, { flat: true }))) : [el("li", { className: "quiet" }, t("scan.savedNone"))]));
  draw();
  const keep = button(t("scan.saveCurrent"), () => {
    saved.unshift({ name: moveName(), at: clock(), scan: S.scan, picked: new Set(S.picked), per: { ...S.per }, mode: S.mode });
    draw();
  }, { primary: true, disabled: !S.picked.size || saved.length >= 20 });
  const d = dialog({ title: t("scan.saved"), body: [list, el("p", { className: "quiet small" }, t("scan.savedNote"))], actions: [button(t("scan.close"), () => d.close()), keep] });
}
const clock = () => new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

function bulk(render) {
  const assign = mode => () => change(() => { for (const id of S.picked) S.per[id] = mode; }, render);
  return el("div", { className: "bulk", role: "group", ariaLabel: t("scan.bulk") }, el("span", { className: "grow" }, plural("scan.selected", S.picked.size, { n: n(S.picked.size) })),
    button(t("method.copy"), assign("copy")), button(t("method.transfer"), assign("transfer")), button(t("method.review"), assign("review")), button(t("method.exclude"), assign("exclude")),
    button(t("scan.undo"), () => { S.mode = undo.mode; S.picked = undo.picked; S.per = undo.per; S.plan = null; undo = null; render(); }, { flat: true, disabled: undo?.scan !== S.scan }),
    button(t("scan.clear"), () => change(() => S.picked.clear(), render), { flat: true }));
}

const status = x => blocked(x) ? chip("quiet", t("scan.notYours")) : x.restricted ? chip("pending", t("scan.someNotYours", { n: n(x.restricted) })) : chip("ok", t("scan.ready"));

function rows(nodes, depth, chain, render) {
  const out = [];
  for (const node of nodes) {
    S.nodes.set(node.id, node);
    if (depth === 0 && !matches(node)) continue;
    const off = blocked(node), inherited = chain.some(c => S.picked.has(c));
    const box = el("input", { type: "checkbox", checked: S.picked.has(node.id) || inherited, disabled: off || inherited, ariaLabel: t("scan.pick", { name: node.name }) });
    box.onclick = event => change(() => {
      const siblings = nodes.filter(x => !blocked(x) && (depth || matches(x)));
      const start = siblings.findIndex(x => x.id === last), end = siblings.indexOf(node);
      (event.shiftKey && start >= 0 ? siblings.slice(Math.min(start, end), Math.max(start, end) + 1) : [node]).forEach(x => select(x, box.checked));
      last = node.id;
    }, render);
    const name = el("td", { className: "name", title: node.reason ?? node.name });
    name.style.setProperty("--depth", depth);
    if (node.folder) {
      const isOpen = open.has(node.id);
      const exp = el("button", { type: "button", className: "expand", ariaExpanded: String(isOpen), ariaLabel: t(isOpen ? "scan.collapse" : "scan.expand", { name: node.name }) }, icon(isOpen ? "down" : "right", 14));
      exp.onclick = async () => {
        if (isOpen) open.delete(node.id);
        else {
          if (!kids.has(node.id)) {
            const scan = S.scan, children = await call("children", { folder: node.id });
            if (scan !== S.scan || !exp.isConnected) return;
            kids.set(node.id, children);
          }
          open.add(node.id);
        }
        render();
      };
      name.append(exp);
    } else name.append(el("span", { className: "noexpand" }));
    name.append(el("label", { className: "pick" }, box, el("span", {}, node.name)));
    let method = "";
    if (S.picked.size) {
      const heldAbove = chain.some(id => HELD.includes(S.per[id]));
      if (!off && box.checked && !heldAbove) {
        const now = S.per[node.id] ?? (inherited ? "" : S.mode);
        method = el("select", { ariaLabel: t("scan.methodFor", { name: node.name }), onchange: ev => change(() => { if (ev.target.value) S.per[node.id] = ev.target.value; else delete S.per[node.id]; }, render) },
          ...[...(inherited ? [""] : []), "copy", "transfer", "review", "exclude"].map(v => el("option", { value: v, selected: v === now }, t(v ? `method.${v}` : "method.inherit"))));
      } else method = el("span", { className: "quiet" }, t(heldAbove && box.checked ? "method.exclude" : "scan.notSelected"));
    }
    out.push(el("tr", {}, name, el("td", { className: "num quiet" }, n(node.files)), el("td", { className: "num quiet" }, node.size),
      S.picked.size ? el("td", {}, method) : null, el("td", { title: node.reason ?? "" }, status(node))));
    if (node.folder && open.has(node.id)) out.push(...rows(kids.get(node.id) ?? [], depth + 1, [...chain, node.id], render));
  }
  return out;
}

/** Storage has folders only by name, so the person types them. Nothing is listed until Plan. */
function storageScope(main) {
  const box = (key, label, hint) => {
    const area = el("textarea", { rows: 4, spellcheck: false, placeholder: "photos/2026/" });
    area.value = D[key].join("\n");
    area.oninput = () => { D[key] = area.value.split("\n").map(s => s.trim()).filter(Boolean); };
    return el("label", { className: "field" }, el("span", {}, t(label)), area, el("small", {}, t(hint)));
  };
  main.append(head(moveName(), null, null, button(t("scan.build"), () => go("plan"), { primary: true })),
    el("div", { className: "twocol" }, box("include", "scan.prefixes", "scan.prefixesHint"), box("exclude", "scan.leaveOut", "scan.leaveOutHint")));
}

/** Shared drives are listed only when asked for: they can be far larger than the account. */
function sharedDrives(changed) {
  const box = el("input", { type: "checkbox", checked: S.sharedDrives });
  box.onchange = async () => {
    box.disabled = true;
    try {
      S.sharedDrives = !!(await quiet("save_shared_drives", { on: box.checked })).shared_drives;
      changed();
    } catch { box.checked = S.sharedDrives; }
    box.disabled = false;
  };
  return el("label", { className: "pick small" }, box, el("span", {}, t("scan.sharedDrives")));
}

export default {
  async render(main, opts = {}) {
    const render = () => go("inventory", { focus: false });
    await openDraft();
    if (!main.isConnected) return;
    if (!S.scan) { undo = last = null; saved = []; kids.clear(); open.clear(); query = ""; show = "all"; }
    if (route() === "storage") return storageScope(main);
    if (!S.accounts.source) {
      main.append(head(moveName()), notice(t("scan.connectFirst"), "", button(t("scan.openConnect"), () => go("connect"))));
      return;
    }
    // "Scan for changes" lists the account again even with a scan in hand; other links reuse it.
    if (opts.rescan === "fresh" || (opts.rescan && !S.scan)) return scan(main, opts.rescan === "fresh", opts.then);
    if (!S.scan) {
      main.append(head(moveName()), el("div", { className: "blank" }, el("h2", {}, t("scan.emptyTitle")), el("p", { className: "quiet" }, t("scan.emptyText", { who: S.accounts.source.email })),
        el("div", { className: "actions" }, button(t("scan.start", { who: S.accounts.source.email }), () => { main.replaceChildren(); scan(main); }, { primary: true }), button(t("scan.sample"), () => go("try"))),
        sharedDrives(() => {}), el("small", {}, t("scan.cost"))));
      return;
    }
    const search = el("input", { type: "search", placeholder: t("scan.search"), value: query, ariaLabel: t("scan.search") });
    search.oninput = () => { query = search.value.trim().toLowerCase(); go("inventory", { focus: false, search: search.value }); };
    const filter = el("select", { ariaLabel: t("scan.show"), onchange: () => { show = filter.value; render(); } }, ...Object.keys(SHOWN).map(v => el("option", { value: v, selected: v === show }, t(`scan.show.${v}`))));
    const found = S.scan.top.filter(x => matches(x) && !blocked(x));
    const body = rows(S.scan.top, 0, [], render);
    main.append(head(moveName(), null, null, button(t("scan.build"), () => go("plan"), { primary: true, disabled: !S.picked.size })),
      el("div", { className: "toolbar" }, search, filter,
        button(t("scan.selectAll", { n: n(found.length) }), () => change(() => found.forEach(x => select(x, true)), render), { disabled: !found.length }),
        button(t("scan.invert"), () => change(() => found.forEach(x => select(x, !S.picked.has(x.id))), render), { flat: true, disabled: !found.length }),
        button(t(filtered() ? "filter.on" : "filter.open"), () => whichFiles(render), { flat: !filtered() }),
        button(t("scan.saved"), () => savedSelections(render), { flat: true }),
        el("span", { className: "grow" }), scannedAt ? el("small", {}, t("scan.at", { at: scannedAt })) : null,
        button(t("scan.again"), () => { main.replaceChildren(); scan(main); }, { flat: true })),
      S.picked.size ? bulk(render) : "",
      body.length ? el("div", { className: "scroller plain tree" }, el("table", {},
        el("thead", {}, el("tr", {}, ...["scan.name", "#scan.items", "#scan.size", ...(S.picked.size ? ["scan.method"] : []), "scan.status"].map(k => el("th", { scope: "col", className: k[0] === "#" ? "num" : "" }, t(k.replace("#", "")))))),
        el("tbody", {}, ...body))) : el("p", { className: "empty" }, t("scan.noMatch"), " ", button(t("scan.clearFilters"), () => { query = ""; show = "all"; render(); }, { flat: true })));
    const picked = [...S.picked].map(id => S.nodes.get(id)).filter(Boolean);
    main.append(el("div", { className: "underline" },
      el("span", {}, picked.length ? plural("scan.total", picked.length, { n: n(picked.length), files: n(picked.reduce((s, x) => s + x.files - x.restricted, 0)) }) : t("scan.hint")),
      S.scan.restricted ? el("small", {}, t("scan.stay")) : null,
      S.picked.size ? button(t("scan.testRules"), () => go("rule", { rule: null }), { flat: true }) : null),
      el("p", { className: "small" }, sharedDrives(() => { main.replaceChildren(); scan(main); })),
      S.scan.calls ? el("p", { className: "quiet small" }, plural("scan.calls", S.scan.calls, { n: n(S.scan.calls) })) : "");
    if (opts.search != null) { search.value = opts.search; search.focus(); }
  },
};

async function scan(main, repeat = false, then = null) {
  const out = el("div", { className: "blank", role: "status" }, el("h2", {}, t("scan.reading", { who: S.accounts.source.email })), el("p", { className: "quiet" }, t("scan.readingText")));
  main.append(head(moveName()), out);
  try {
    S.scan = await call("scan");
    scannedAt = clock();
    undo = last = null; saved = []; S.per = {}; S.mode = "copy";
    S.nodes.clear(); kids.clear(); open.clear(); S.picked.clear(); S.plan = null;
    S.scan.top.forEach(x => S.nodes.set(x.id, x));
    if (repeat) rereadDraft();  // a repeat run covers what the saved spec covers
  } catch {
    out.replaceChildren(el("h2", {}, t("scan.partTitle")), el("p", { className: "quiet" }, t("scan.partText")), el("div", { className: "actions" }, button(t("scan.again"), () => { main.replaceChildren(); scan(main); }, { primary: true })));
    return;
  }
  if (!main.isConnected) return;
  if (then === "changes") { await openDraft(); return go("plan", { changes: true }); }
  go("inventory", { focus: false });
}
