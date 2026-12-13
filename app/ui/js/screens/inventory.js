// 3. Inventory: read-only scan of A. Selection only changes local scope.
import { el, button, chip, call, busy, head, metrics, notice, icon, n, plural } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";

const open = new Set();          // folders expanded in this window
const kids = new Map();          // folder id -> child nodes
let query = "", showExcluded = true;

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
    const blocked = !!node.reason || (node.restricted && node.restricted === node.files);
    if (blocked && !showExcluded) continue;
    if (query && depth === 0 && !node.name.toLowerCase().includes(query)) continue;
    const inherited = chain.some(c => S.picked.has(c));
    const box = el("input", { type: "checkbox", checked: pickedVia(node.id, chain), disabled: blocked || inherited, ariaLabel: `Move ${node.name}` });
    box.onchange = () => { box.checked ? S.picked.add(node.id) : S.picked.delete(node.id); rerender(); };
    const name = el("td", { className: "name", title: node.reason ?? node.name });
    name.style.setProperty("--depth", depth);
    const pick = el("label", { className: "pick" }, box, el("span", {}, node.name + (node.folder ? "/" : "")));
    if (node.folder) {
      const exp = el("button", { type: "button", className: "expand", ariaExpanded: String(open.has(node.id)), ariaLabel: `${open.has(node.id) ? "Collapse" : "Expand"} ${node.name}` }, icon(open.has(node.id) ? "down" : "right", 16));
      exp.onclick = async () => {
        if (open.has(node.id)) open.delete(node.id);
        else { if (!kids.has(node.id)) kids.set(node.id, await call("children", { folder: node.id })); open.add(node.id); }
        rerender();
      };
      name.append(exp);
    }
    name.append(pick);
    out.push(el("tr", {}, name,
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
    if (!S.accounts.source) {
      main.append(head("Inventory", chip("info", "Read only")), notice("Connect account A first.", "", button("Open accounts", () => go("accounts"))));
      return;
    }
    const scanBtn = button(S.scan ? "Scan again" : "Scan account A", async ev => busy(ev.currentTarget, () => scan(main)));
    const build = button("Build plan", () => go("plan"), { primary: !!S.scan, disabled: !S.scan || !S.picked.size });
    main.append(head("Inventory", chip("info", "Read only"), [el("b", {}, "A"), S.accounts.source.email], scanBtn, build));
    if (opts.rescan && !S.scan) return scan(main);
    if (!S.scan) { main.append(notice("No scan yet. Read files and folders from A.", "")); return; }

    const picked = [...S.picked].map(id => S.nodes.get(id)).filter(Boolean);
    const files = picked.reduce((s, x) => s + x.files - x.restricted, 0);
    main.append(metrics([["Scanned", n(S.scan.files)], ["Size", S.scan.size], ["Restricted", n(S.scan.restricted)], ["Scan", "Complete"]]));

    const search = el("input", { type: "search", placeholder: "Search top-level names", value: query, ariaLabel: "Search top-level names" });
    search.oninput = () => { query = search.value.trim().toLowerCase(); rerender(); };
    const excl = el("button", { type: "button", ariaPressed: String(showExcluded) }, "Show excluded");
    excl.onclick = () => { showExcluded = !showExcluded; rerender(); };
    const body = rows(S.scan.top, 0, [], rerender);
    main.append(el("div", { className: "box tree" },
      el("div", { className: "boxhead" }, el("div", { className: "row grow" }, search, excl)),
      body.length ? el("div", { className: "scroller" }, el("table", {},
        el("thead", {}, el("tr", {}, ...["Folder or file", "Ownership", "#Items", "#Size", "Status"].map(h => el("th", { scope: "col", className: h.startsWith("#") ? "num" : "" }, h.replace("#", ""))))),
        el("tbody", {}, ...body))) : el("p", { className: "empty" }, "No items match these filters. ", button("Clear filters", () => { query = ""; showExcluded = true; rerender(); }, { flat: true })),
      el("div", { className: "boxfoot" }, el("span", { className: "mono" }, S.picked.size ? `Selected ${plural(files, "file")} in ${plural(S.picked.size, "item")}` : "Nothing selected yet"),
        el("span", { className: "quiet" }, `${n(S.scan.restricted)} restricted items will remain in A.`))));
    if (S.focusSearch) search.focus();
  },
};

async function scan(main) {
  main.querySelector(".metrics")?.remove();
  const status = el("p", { role: "status" }, "Scanning A. This reads names and sizes only…");
  main.append(status);
  try {
    S.scan = await call("scan");
    S.nodes.clear(); kids.clear(); open.clear(); S.picked.clear(); S.plan = null;
    S.scan.top.forEach(x => S.nodes.set(x.id, x));
  } catch {
    status.textContent = "This scan is incomplete. Scan again before building the plan.";
    return;
  }
  go("inventory", { focus: false });
}
