// Accounts: every place files can come from or go to, and one page for each.
import { el, button, chip, call, quiet, busy, head, subhead, line, lines, table, notice, confirm, dialog, say, n } from "../ui.js";
import { S, useAccounts } from "../state.js";
import { go } from "../app.js";
import { addAccount } from "../addaccount.js";
import { keyInputs, secretInput } from "../keycard.js";
import { AWS_REGIONS, typeName } from "../providers.js";
import { t, plural } from "../strings.js";

const link = (label, onclick) => el("button", { type: "button", className: "link rowname", onclick }, label);
const add = () => addAccount({ done: () => go("accounts") });
const ready = e => e.keys_saved || !e.key_vars?.length;
const keyChip = e => ready(e) ? chip("ok", t("connect.ready")) : chip("pending", t("accounts.keyMissing"));

export default {
  async render(main) {
    const title = t("place.accounts");
    main.append(head(title), el("p", { role: "status", className: "quiet" }, t("connect.checking")));
    const [got, endpoints] = await Promise.all([quiet("accounts").catch(() => null), quiet("list_endpoints").catch(() => [])]);
    if (!main.isConnected) return;
    if (!got) {
      main.replaceChildren(head(title), notice(t("connect.failed"), "error", button(t("connect.retry"), () => go("accounts"))));
      return;
    }
    useAccounts(got);
    const rows = [...["source", "dest"].filter(side => got[side]).map(side => [link(got[side].email, () => go("account", { side })), { note: typeName("google") }, { note: t(`accounts.side.${side}`) }, chip("ok", t("connect.connected"))]),
      ...endpoints.map(e => [link(e.name, () => go("account", { name: e.name })), { note: typeName(e.kind) }, { note: t(e.approved ? "accounts.side.both" : "accounts.side.source") }, keyChip(e)])];
    if (!rows.length) {
      main.replaceChildren(head(title), el("div", { className: "blank" }, el("h2", {}, t("accounts.none")), el("p", { className: "quiet" }, t("accounts.noneText")), el("div", {}, button(t("connect.addAccount"), add, { primary: true }))));
      return;
    }
    main.replaceChildren(head(title, null, null, button(t("connect.addAccount"), add, { primary: true })),
      el("div", { className: "plain" }, table([t("accounts.name"), t("connect.type"), t("accounts.usedFor"), t("connect.status")], rows, title)));
  },
};

let shown = null;  // the account page last opened
export const account = {
  async render(main, opts = {}) {
    shown = opts.side || opts.name ? opts : shown;
    if (!shown) return go("accounts");
    const back = () => go("accounts"), again = () => go("account", { focus: false });
    if (shown.side) {
      const side = shown.side, got = await quiet("accounts").catch(() => null);
      if (!main.isConnected) return;
      if (got) useAccounts(got);
      const a = S.accounts[side];
      if (!a) return back();
      main.append(subhead(t("place.accounts"), back, a.email, null, button(t("accounts.again"), ev => busy(ev.currentTarget, again))), lines(
        line(t("connect.status"), got ? chip("ok", t("connect.connected")) : chip("pending", t("accounts.unknown"))),
        line(t("accounts.usedFor"), t(`accounts.for.${side}`)),
        line(t("accounts.storage"), a.limit ? t("accounts.usedOf", { used: a.used, limit: a.limit }) : t("accounts.usedOnly", { used: a.used || "0" }), a.free ? t("chat.free", { free: a.free }) : null),
        line(typeName("google"), t(side === "source" ? "accounts.driveFrom" : "accounts.driveTo"), t(side === "source" ? "accounts.driveFromNote" : "accounts.driveToNote")),
        line(t("connect.gmail"), t("accounts.gmail"), t("accounts.gmailNote"), button(t("accounts.open"), () => go("mail"), { disabled: !S.accounts.source })),
        line(t("accounts.disconnect"), t("accounts.disconnectText"), t("accounts.disconnectNote"), button(t("accounts.disconnect"), () => confirm({
          title: t("accounts.disconnectAsk", { who: a.email }), text: t("accounts.disconnectWarn"), yes: t("accounts.disconnect"),
          run: async () => { await quiet("disconnect", { account: side }); useAccounts({ ...S.accounts, [side]: null }); back(); },
        }), { disabled: S.running }))));
      return;
    }
    const e = (await quiet("list_endpoints").catch(() => [])).find(x => x.name === shown.name);
    if (!main.isConnected) return;
    if (!e) return back();
    const single = e.key_vars?.length === 1;
    const region = AWS_REGIONS.find(([id]) => id === e.region)?.[1] ?? e.region;
    const test = button(t("storage.test"), ev => busy(ev.currentTarget, async () => tested(e, await call("endpoint_test", { name: e.name }), again)));
    main.append(subhead(t("place.accounts"), back, e.name, null, test), lines(
      line(t("connect.status"), keyChip(e), t("accounts.testHint")),
      line(t("accounts.location"), [typeName(e.kind), region].filter(Boolean).join(", "), e.bucket ? el("code", {}, e.bucket) : null),
      line(t("accounts.keys"), t(!e.key_vars?.length ? "storage.keysNone" : e.keys_saved ? "accounts.keysSaved" : "accounts.keysMissing"),
        e.key_vars?.length ? t("accounts.keysEnv", { vars: e.key_vars.join(", ") }) : null,
        ...(e.key_vars?.length ? [button(t(e.keys_saved ? "storage.replaceKeys" : "storage.addKeys"), () => keys(e, single, again))] : []),
        ...(e.keys_saved ? [button(t("storage.forgetKeys"), ev => busy(ev.currentTarget, async () => { await call("forget_endpoint_keys", { name: e.name }); say(t("storage.keysForgotten", { name: e.name })); again(); }))] : [])),
      line(t("accounts.usedFor"), t(e.approved ? "accounts.side.both" : "accounts.side.source"), t(e.approved ? "accounts.allowed" : "accounts.notAllowed"),
        button(t(e.approved ? "accounts.stopCopies" : "connect.approve"), ev => busy(ev.currentTarget, () => allow(e, !e.approved, again)))),
      line(t("accounts.remove"), t("accounts.removeText"), t("accounts.removeNote"), button(t("accounts.remove"), () => confirm({
        title: t("accounts.removeAsk", { name: e.name }), text: t("accounts.removeNote"), yes: t("accounts.remove"),
        run: async () => { await quiet("endpoint_remove", { name: e.name }); say(t("storage.forgotten", { name: e.name })); back(); },
      })))));
  },
};

async function allow(e, approved, done) {
  await call("endpoint_destination", { name: e.name, approved });
  say(t(approved ? "storage.nowApproved" : "storage.nowUnapproved", { name: e.name }));
  done();
}

function tested(e, r, done) {
  const row = (label, value) => el("div", {}, el("dt", {}, t(label)), el("dd", {}, value));
  const d = dialog({ title: t("accounts.testOk", { name: e.name }), body: [el("dl", { className: "compact" },
    row("accounts.testList", chip("ok", plural("accounts.testSeen", r.listed, { n: n(r.listed) + (r.more ? "+" : "") }))),
    row("accounts.testRead", r.read_ok ? chip("ok", t("accounts.works")) : chip("quiet", t("accounts.testNothing"))),
    row("accounts.testWrite", chip("quiet", t("accounts.testNoWrite")))),
  e.approved ? null : el("p", { className: "quiet small" }, t("connect.approveText"))].filter(Boolean),
  actions: [button(t("scan.close"), () => d.close()), ...(e.approved ? [] : [button(t("connect.approve"), ev => busy(ev.currentTarget, async () => { await allow(e, true, done); d.close(); }))])] });
}

// Keys go straight into the keychain (SE-4). They are never shown again.
function keys(e, single, done) {
  const sas = e.key_vars[0].endsWith("_SAS_TOKEN");
  const form = !single ? keyInputs() : e.kind === "gcs" ? secretInput(t("keys.gcsLabel"), t("keys.gcsHint"), { multiline: true })
    : sas ? secretInput(t("keys.sasLabel"), t("keys.sasHint")) : secretInput(t("keys.azureKeyLabel"), t("keys.azureKeyHint"));
  confirm({ title: t("keys.for", { name: e.name }), text: form.view, yes: t("storage.saveKeys"), run: async () => {
    const v = form.value(), bad = form.check();
    if (bad || !v) throw bad ?? t("storage.keysEmpty");
    try { await quiet("save_endpoint_keys", { name: e.name, keyId: v.keyId, secret: v.secret }); } finally { form.clear(); }
    say(t("storage.keysStored", { name: e.name }));
    done();
  } });
}
