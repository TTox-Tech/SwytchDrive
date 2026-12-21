// 3. Inventory: read-only scan of A. Selection only changes local scope.
import { el, button, chip, call, busy, head, metrics, notice, icon, n, plural } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { gmailAddon } from "./mail.js";

const open = new Set();          // folders expanded in this window
const kids = new Map();          // folder id -> child nodes
let query = "", showExcluded = true;

let undo, last, drafts = [], current = 0;
const eligible = node => !node.reason && !(node.restricted && node.restricted === node.files);
const matches = node => eligible(node) && node.name.toLowerCase().includes(query);

function change(edit, render) {
  undo = { mode: S.mode, scan: S.scan, picked: new Set(S.picked), per: { ...S.per } };
  edit();
  const keep = new Set(S.picked);
  for (const parent of keep) for (const child of kids.get(parent) ?? []) keep.add(child.id);
  for (const id of Object.keys(S.per)) if (!keep.has(id)) delete S.per[id];
  S.plan = null;
  render();
}

// A selected ancestor covers its descendants. Drop redundant selections and stale methods.
function select(node, checked) {
  if (!checked) return S.picked.delete(node.id);
  const queue = [node];
  const seen = new Set();
  while (queue.length) {
    const current = queue.pop();
    if (seen.has(current.id)) continue;
    seen.add(current.id);
    for (const child of kids.get(current.id) ?? []) {
      S.picked.delete(child.id);
      queue.push(child);
    }
  }
  S.picked.add(node.id);
}

function toolbar(render) {
  if (drafts.length && drafts[0].scan !== S.scan) { drafts = []; current = 0; }
  const picker = el("select", { ariaLabel: "Saved selections", disabled: !drafts.length },
    ...drafts.map((d,i) => el("option", { value: String(i), selected: current === i }, `Draft ${i+1} · ${d.picked.size} selected · ${d.mode}`)));
  picker.onchange = () => { current = Number(picker.value); };
  const roots = S.scan.top.filter(matches);
  const edit = fn => () => change(fn, render);
  const assign = mode => edit(() => {
    for (const id of S.picked) S.per[id] = mode;
  });
  const none = !S.picked.size;
  return el("div", { className: "bulk" },
    button("Select matching roots", edit(() => roots.forEach(x => select(x, true))), { disabled: !roots.length }),
    button("Invert roots", edit(() => roots.forEach(x => select(x, !S.picked.has(x.id)))), { disabled: !roots.length }),
    button("Clear selection", edit(() => S.picked.clear()), { disabled: none }),
    button("Undo", () => {
      S.mode = undo.mode; S.picked = undo.picked; S.per = undo.per; S.plan = null; undo = null; render();
    }, { disabled: !S.scan || undo?.scan !== S.scan }),
    button("Set copy", assign("copy"), { disabled: none }),
    button("Set transfer", assign("transfer"), { disabled: none }),
    button("Hold for review", assign("review"), { disabled: none }),
    button("Exclude", assign("exclude"), { disabled: none }),
    button("Save selection", () => { current = drafts.length; drafts.push({ scan: S.scan, picked: new Set(S.picked), per: { ...S.per }, mode: S.mode }); render(); }, { disabled: none || drafts.length >= 20 }),
    drafts.length ? picker : null,
    button("Restore selection", edit(() => {
      const preset = drafts[current];
      S.picked = new Set(preset.picked); S.per = { ...preset.per }; S.mode = preset.mode;
    }), { disabled: !drafts.length }),
    drafts.length ? button("Discard draft", () => { drafts.splice(current, 1); current = Math.max(0, current - 1); render(); }) : null,
    button("Check rule impact", () => go("studio", { tab: "Impact" }), { disabled: none }),
    el("span", { className: "quiet small" }, "Actions include hidden roots. Nested overrides stay in effect. Review and Exclude keep files out of the job. Up to 20 drafts for this scan only. Restore and review one at a time. Nothing starts automatically."));
}

function statusOf(node) {
  if (node.reason) return chip("bad", "Blocked");
  if (node.restricted && node.restricted === node.files) return chip("bad", "Blocked");
  if (node.restricted) return chip("pending", `${n(node.restricted)} stay in A`);
  return chip("ok", "Ready");
}

/** A node is picked if it or any folder above it is ticked. */
function pickedVia(id, chain) { return S.picked.has(id) || chain.some(c => S.picked.has(c)); }

function rows(nodes, depth, chain, rerender) {
  const out = [];
  for (const node of nodes) {
    S.nodes.set(node.id, node);
    const blocked = !eligible(node);
    if (blocked && !showExcluded) continue;
    if (query && depth === 0 && !node.name.toLowerCase().includes(query)) continue;
    const inherited = chain.some(c => S.picked.has(c));
    const box = el("input", { type: "checkbox", checked: pickedVia(node.id, chain), disabled: blocked || inherited, ariaLabel: `Move ${node.name}` });
    box.onclick = event => change(() => {
      const siblings = nodes.filter(x => eligible(x) && (depth || matches(x)));
      const start = siblings.findIndex(x => x.id === last);
      const end = siblings.indexOf(node);
      const range = event.shiftKey && start >= 0 ? siblings.slice(Math.min(start, end), Math.max(start, end) + 1) : [node];
      range.forEach(x => select(x, box.checked));
      last = node.id;
    }, rerender);
    const name = el("td", { className: "name", title: node.reason ?? node.name });
    name.style.setProperty("--depth", depth);
    const pick = el("label", { className: "pick" }, box, el("span", {}, node.name + (node.folder ? "/" : "")));
    if (node.folder) {
      const exp = el("button", { type: "button", className: "expand", ariaExpanded: String(open.has(node.id)), ariaLabel: `${open.has(node.id) ? "Collapse" : "Expand"} ${node.name}` }, icon(open.has(node.id) ? "down" : "right", 16));
      exp.onclick = async () => {
        if (open.has(node.id)) open.delete(node.id);
        else {
          if (!kids.has(node.id)) {
            const scan = S.scan;
            const children = await call("children", { folder: node.id });
            if (scan !== S.scan || !exp.isConnected) return;
            kids.set(node.id, children);
          }
          open.add(node.id);
        }
        rerender();
      };
      name.append(exp);
    }
    name.append(pick);
    const heldParent = chain.some(id => ["review", "exclude"].includes(S.per[id]));
    const method = S.per[node.id] ?? (inherited ? "" : S.mode);
    const actions = [["copy", "Copy"], ["transfer", "Transfer"], ["review", "Review"], ["exclude", "Exclude"]];
    if (inherited) actions.unshift(["", "Inherit"]);
    const choice = !blocked && box.checked && !heldParent ? el("select", {
      ariaLabel: "Method for " + node.name, onchange: ev => change(() => {
        if (ev.target.value) S.per[node.id] = ev.target.value;
        else delete S.per[node.id];
      }, rerender),
    }, ...actions.map(([value, label]) => el("option", { value, selected: method === value }, label))) : null;
    out.push(el("tr", {}, name, el("td", {}, choice ?? (heldParent ? "Held" : "—")),
      el("td", {}, node.reason || (node.restricted && node.restricted === node.files) ? "Other" : node.restricted ? "Mixed" : "Mine"),
      el("td", { className: "num" }, n(node.files)),
      el("td", { className: "num" }, node.size),
      el("td", { title: node.reason ?? "" }, statusOf(node))));
    if (node.folder && open.has(node.id)) out.push(...rows(kids.get(node.id) ?? [], depth + 1, [...chain, node.id], rerender));
  }
  return out;
}

export default {
  hint: "Reads file and folder names, sizes and owners from A. Nothing is changed.",
  async render(main, opts = {}) {
    const rerender = () => go("inventory", { focus: false });
    if (!S.scan) { undo = last = null; drafts = []; current = 0; kids.clear(); open.clear(); query = ""; }
    const demo = button("Try sample folders", () => go("rehearsal"));
    if (!S.accounts.source) {
      main.append(head("Scan", chip("info", "Read only"), null, demo), notice("Connect account A first.", "", button("Open Connect", () => go("accounts"))));
      return;
    }
    const scanBtn = button(S.scan ? "Scan again" : "Scan account A", async ev => busy(ev.currentTarget, () => scan(main)));
    const build = button("Build plan", () => go("plan"), { primary: !!S.scan, disabled: !S.scan || !S.picked.size });
    main.append(head("Scan", chip("info", "Read only"), [el("b", {}, "A"), S.accounts.source.email], demo, scanBtn, build));
    // "Scan for changes" lists A again even with a scan in hand; other links reuse it.
    if (opts.rescan === "fresh" || (opts.rescan && !S.scan)) return scan(main);
    const gmail = gmailAddon();
    if (!S.scan) { main.append(notice("No scan yet. Read files and folders from A.", "")); if (gmail) main.append(gmail); return; }

    const picked = [...S.picked].map(id => S.nodes.get(id)).filter(Boolean);
    const files = picked.reduce((s, x) => s + x.files - x.restricted, 0);
    main.append(metrics([["Scanned", n(S.scan.files)], ["Size", S.scan.size], ["Restricted", n(S.scan.restricted)],
      // Each listing is a billed Swytchcode call; a reused scan made none.
      ["Swytchcode calls", S.scan.calls ? n(S.scan.calls) : "None, reused"]]));
    if (S.scan.month_calls) main.append(el("p", { className: "quiet" }, `${n(S.scan.month_calls)} billed Swytchcode calls this month from this device.`));

    const search = el("input", { type: "search", placeholder: "Search top-level names", value: query, ariaLabel: "Search top-level names" });
    search.oninput = () => { query = search.value.trim().toLowerCase(); go("inventory", { focus: false, search: search.value }); };
    const excl = el("button", { type: "button", ariaPressed: String(showExcluded) }, "Show excluded");
    excl.onclick = () => { showExcluded = !showExcluded; rerender(); };
    const body = rows(S.scan.top, 0, [], rerender);
    main.append(el("div", { className: "box tree" },
      el("div", { className: "boxhead" }, el("div", { className: "row grow" }, search, excl)),
      toolbar(rerender),
      body.length ? el("div", { className: "scroller" }, el("table", {},
        el("thead", {}, el("tr", {}, ...["Folder or file", "Method", "Ownership", "#Items", "#Size", "Status"].map(h => el("th", { scope: "col", className: h.startsWith("#") ? "num" : "" }, h.replace("#", ""))))),
        el("tbody", {}, ...body))) : el("p", { className: "empty" }, "No items match these filters. ", button("Clear filters", () => { query = ""; showExcluded = true; rerender(); }, { flat: true })),
      el("div", { className: "boxfoot" }, el("span", { className: "mono" }, S.picked.size ? `Selected ${plural(files, "file")} in ${plural(S.picked.size, "item")}` : "Nothing selected yet"),
        el("span", { className: "quiet" }, `${n(S.scan.restricted)} restricted items will remain in A.`))));
    if (gmail) main.append(gmail);
    if (opts.search != null) search.value = opts.search;
    if (S.focusSearch || opts.search != null) search.focus();
  },
};

async function scan(main) {
  main.querySelector(".metrics")?.remove();
  const status = el("p", { role: "status" }, "Scanning A. This reads names and sizes only…");
  main.append(status);
  try {
    S.scan = await call("scan");
    undo = last = null; drafts = []; current = 0; S.per = {}; S.mode = "copy";
    S.nodes.clear(); kids.clear(); open.clear(); S.picked.clear(); S.plan = null;
    S.scan.top.forEach(x => S.nodes.set(x.id, x));
  } catch {
    status.textContent = "This scan is incomplete. Scan again before building the plan.";
    return;
  }
  go("inventory", { focus: false });
}
