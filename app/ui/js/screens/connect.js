// 1. Connect: where the files are now and where they go. Google accounts and storage sit in one list.
import { el, button, chip, call, quiet, busy, head, notice } from "../ui.js";
import { S, useAccounts } from "../state.js";
import { go } from "../app.js";
import { D, openDraft, moveName, route, samePlace, isDrive } from "../movedraft.js";
import { addAccount } from "../addaccount.js";
import { typeName } from "../providers.js";
import { t } from "../strings.js";

const KEY = { source: "source", dest: "destination" };
const facts = rows => el("dl", {}, ...rows.filter(Boolean).map(([k, v]) => el("div", {}, el("dt", {}, t(k)), el("dd", {}, v))));

function side(name, endpoints, rerender) {
  const key = KEY[name], place = D[key], google = S.accounts[name];
  const label = t(name === "source" ? "connect.from" : "connect.to");
  const options = [];
  if (google) options.push([{ kind: "google_drive", account: google.email }, t("connect.google", { email: google.email })]);
  for (const e of endpoints) options.push([{ kind: "endpoint", name: e.name }, t("connect.storage", { name: e.name, type: typeName(e.kind) })]);
  const add = () => addAccount({ side: name, done: place => { D[key] = place; rerender(); } });
  const box = el("section", { className: "box", ariaLabel: label }, el("div", { className: "sidehead" }, el("h2", {}, label)));
  if (!options.length) {
    box.firstChild.append(el("p", { className: "quiet" }, t(S.accounts[`${name}_issue`] ? "connect.issue" : name === "source" ? "connect.noneFrom" : "connect.noneTo")),
      button(t("connect.addAccount"), add, { primary: name === "source" || !!S.accounts.source }));
    return box;
  }
  const at = options.findIndex(([p]) => samePlace(p, place));
  const pick = el("select", {}, at < 0 ? el("option", { value: "", selected: true, disabled: true }, t("connect.choose")) : null,
    ...options.map(([, text], i) => el("option", { value: String(i), selected: i === at }, text)), el("option", { value: "add" }, t("connect.another")));
  pick.onchange = () => {
    if (pick.value === "add") { pick.value = at < 0 ? "" : String(at); return add(); }
    D[key] = options[Number(pick.value)][0];
    if (key === "source" && !isDrive(D.source)) S.picked.clear();
    rerender();
  };
  box.firstChild.append(el("label", { className: "field" }, el("span", {}, t("connect.account")), pick));
  if (at < 0) return box;
  if (isDrive(place)) {
    box.append(facts([["connect.status", chip("ok", t("connect.connected"))],
      name === "source" ? ["connect.used", google.used || "0"] : ["connect.free", google.free ?? t("connect.noLimit")],
      ["connect.access", t(name === "source" ? "connect.reads" : "connect.adds")]]));
    // Gmail belongs to a Google source and signs in on its own.
    if (name === "source" && route() === "drive") box.append(el("div", { className: "boxfoot" },
      el("div", {}, el("strong", {}, t("connect.gmail")), el("br"), el("small", {}, t("connect.gmailText"))), button(t("connect.gmailOpen"), () => go("mail"))));
    return box;
  }
  const e = endpoints.find(x => x.name === place.name);
  const ready = e.keys_saved || !e.key_vars?.length;
  box.append(facts([["connect.status", ready ? chip("ok", t("connect.ready")) : chip("pending", t("connect.keyMissing"))],
    ["connect.type", typeName(e.kind)], e.bucket ? ["connect.bucket", e.bucket] : null,
    ["connect.access", name === "source" ? t("connect.reads") : t(e.approved ? "connect.adds" : "connect.notApproved")]]));
  if (name === "dest" && !e.approved) box.append(el("div", { className: "boxfoot" }, el("small", {}, t(e.changed ? "storageMove.changedText" : "connect.approveText")),
    button(t("connect.approve"), ev => busy(ev.currentTarget, async () => { await call("endpoint_destination", { name: e.name, approved: true }); rerender(); }))));
  return box;
}

export default {
  async render(main) {
    const rerender = () => go("connect", { focus: false });
    main.append(head(t("draft.new")), el("p", { role: "status", className: "quiet" }, t("connect.checking")));
    const [got, endpoints] = await Promise.all([quiet("accounts").catch(() => null), quiet("list_endpoints").catch(() => [])]);
    if (!main.isConnected) return;
    if (!got) {
      main.replaceChildren(head(t("draft.new")), notice(t("connect.failed"), "error", button(t("connect.retry"), rerender)));
      return;
    }
    useAccounts(got);
    await openDraft();
    if (!main.isConnected) return;
    const same = samePlace(D.source, D.destination), kind = route();
    const next = button(t("connect.continue"), () => go("inventory"), { primary: true, disabled: same || !["drive", "storage"].includes(kind) });
    main.replaceChildren(head(moveName(), null, null, next),
      el("div", { className: "accounts" }, side("source", endpoints, rerender), side("dest", endpoints, rerender)));
    if (same) main.append(notice(t("connect.same"), "warn"));
    else if (kind === "mixed") main.append(notice(t("connect.mixed"), "warn"));
    else if (kind === "drive" && got.dest.free_bytes != null && got.dest.free_bytes < got.source.used_bytes)
      main.append(notice(t("connect.lowSpace", { free: got.dest.free, used: got.source.used }), "warn"));
  },
};
