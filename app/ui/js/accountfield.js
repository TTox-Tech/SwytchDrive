// The source or destination account inside a form: use what already exists, or set up a new one. A new
// account starts with its type, then shows that provider's standard settings. Google connects
// through Google's own sign-in; storage is saved as an endpoint file (no keys, ever).
import { el, quiet, signInLink, connectionProblem } from "./ui.js";
import { S } from "./state.js";
import { keyInputs, secretInput } from "./keycard.js";
import { AWS_REGIONS, OCI_REGIONS, AWS_CLASSES, R2_CLASSES, GCS_CLASSES, TYPES, typeName, keyVars } from "./providers.js";
import { t } from "./strings.js";

const EMAIL = /^[^@\s]+@[^@\s]+$/;
const NAME = /^[a-z0-9-]{1,32}$/;
let seq = 0;
const uid = () => `acct-${++seq}`;

// One labelled row. Every control gets its label by id, so screen readers and tests find it.
function row(label, control, hint) {
  const id = uid();
  control.setAttribute("aria-labelledby", id);
  return el("div", { className: "askfield" }, el("span", { className: "label", id }, label), control, hint ? el("small", { className: "quiet" }, hint) : null);
}
const text = (props = {}) => el("input", { type: "text", maxLength: 256, autocomplete: "off", spellcheck: false, ...props });
function select(placeholder, options) {
  const s = el("select", {}, el("option", { value: "", disabled: true, selected: true }, placeholder));
  for (const [value, label, soon] of options) s.append(el("option", { value, disabled: !!soon }, soon ? t("acct.soon", { label }) : label));
  return s;
}
function pills(options, name = uid()) {
  const box = el("div", { className: "pills", role: "radiogroup" });
  options.forEach(([value, label], i) => box.append(el("label", {}, el("input", { type: "radio", name, value, checked: i === 0 }), el("span", {}, label))));
  box.value = () => box.querySelector("input:checked")?.value ?? "";
  box.onchange = () => box.dispatchEvent(new Event("pick"));
  return box;
}

/** Fields for one provider type. read() returns { fields } for the engine or { error }. */
function providerFields(type, side) {
  const dest = side === "dest";
  const name = text({ placeholder: t("acct.nameEg"), maxLength: 32 });
  const bucket = text({ placeholder: "bucket-name", maxLength: 63 });
  // Keys: the key card saves them in the keychain; environment variables still work.
  const card = keyInputs();
  const envNote = el("small", { className: "quiet", role: "note" });
  const keys = el("div", { className: "askgroup" }, ...card.view, envNote);
  keys.card = card;
  const showKeys = () => {
    const n = name.value.trim();
    envNote.textContent = NAME.test(n) ? t("acct.envBoth", { vars: keyVars(n).join(", ") }) : t("acct.envBothNoName");
  };
  name.oninput = showKeys;
  showKeys();
  const nameRow = row(t("acct.name"), name, t("acct.nameHint"));
  const need = (v, label) => (v ? null : t("acct.required", { label }));
  const base = () => {
    const n = name.value.trim();
    if (!NAME.test(n)) return { error: t("acct.nameRule") };
    return { n };
  };
  const classSel = list => select(t("acct.bucketDefault"), list.map(c => [c, c]));

  if (type === "google") {
    const email = el("input", { type: "email", maxLength: 254, autocomplete: "off", spellcheck: false, placeholder: "name@gmail.com" });
    return { view: [row(t("acct.email"), email, t("acct.emailHint"))], google: true,
      read: () => (EMAIL.test(email.value.trim()) ? { email: email.value.trim() } : { error: t("acct.emailRule") }),
      email };
  }
  if (type === "local") {
    const root = text({ placeholder: "/home/you/Archive" });
    return { view: [nameRow, row(t("acct.folder"), root, t("acct.folderHint"))], read: () => {
      const b = base(); if (b.error) return b;
      const r = root.value.trim();
      if (!r.startsWith("/") && !/^[A-Za-z]:\\/.test(r)) return { error: t("acct.folderRule") };
      return { fields: { name: b.n, kind: "local", root: r }, summary: t("acct.atFolder", { folder: r }) };
    } };
  }
  if (type === "aws") {
    const region = select(t("acct.chooseRegion"), AWS_REGIONS.map(([id, label]) => [id, `${label} · ${id}`]));
    const creds = pills([["env", t("acct.accessKeys")], ["ambient", t("acct.awsHere")]]);
    const profile = text({ placeholder: "default", maxLength: 64 });
    const profileRow = row(t("acct.profile"), profile, t("acct.profileHint"));
    const endpoint = text({ placeholder: "https://…", maxLength: 256 });
    const storage = classSel(AWS_CLASSES);
    const enc = pills([["", t("acct.bucketDefault")], ["s3", "SSE-S3"], ["kms", "SSE-KMS"]]);
    const kms = text({ placeholder: t("acct.kmsEg"), maxLength: 256 });
    const kmsRow = row(t("acct.kms"), kms, t("acct.kmsHint"));
    const sync = () => {
      profileRow.hidden = creds.value() !== "ambient";
      keys.hidden = creds.value() === "ambient";
      kmsRow.hidden = enc.value() !== "kms";
    };
    creds.addEventListener("pick", sync); enc.addEventListener("pick", sync); sync();
    const more = el("details", {}, el("summary", {}, t("acct.more")), row(t("acct.address"), endpoint, t("acct.addressAws")),
      ...(dest ? [row(t("acct.class"), storage), row(t("acct.encryption"), enc), kmsRow] : []));
    return { view: [nameRow, row(t("acct.bucket"), bucket), row(t("acct.region"), region), row(t("acct.signIn"), creds), profileRow, keys, more], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(bucket.value.trim(), t("acct.bucket")) || need(region.value, t("acct.region")); if (miss) return { error: miss };
      const ambient = creds.value() === "ambient";
      const f = { name: b.n, kind: "s3", provider: "aws", bucket: bucket.value.trim(), region: region.value, ambient_credentials: ambient };
      if (ambient && profile.value.trim()) f.profile = profile.value.trim();
      if (endpoint.value.trim()) f.endpoint = endpoint.value.trim();
      if (dest && storage.value) f.storage_class = storage.value;
      if (dest && enc.value()) f.encryption = { mode: enc.value(), ...(enc.value() === "kms" && kms.value.trim() ? { kms_key_id: kms.value.trim() } : {}) };
      return { fields: f, summary: t("acct.atBucketRegion", { bucket: f.bucket, region: f.region }), keys: !ambient };
    } };
  }
  if (type === "r2") {
    const account = text({ placeholder: t("acct.r2Eg"), maxLength: 32 });
    const storage = classSel(R2_CLASSES);
    return { view: [nameRow, row(t("acct.bucket"), bucket), row(t("acct.r2Id"), account, t("acct.r2Hint")), ...(dest ? [row(t("acct.class"), storage)] : []), keys], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(bucket.value.trim(), t("acct.bucket")); if (miss) return { error: miss };
      if (!/^[0-9a-fA-F]{32}$/.test(account.value.trim())) return { error: t("acct.r2Rule") };
      const f = { name: b.n, kind: "s3", provider: "r2", bucket: bucket.value.trim(), account_id: account.value.trim() };
      if (dest && storage.value) f.storage_class = storage.value;
      return { fields: f, summary: t("acct.atBucket", { bucket: f.bucket }), keys: true };
    } };
  }
  if (type === "oci") {
    const ns = text({ placeholder: t("acct.nsEg"), maxLength: 64 });
    const region = select(t("acct.chooseRegion"), OCI_REGIONS.map(r => [r, r]));
    return { view: [nameRow, row(t("acct.bucket"), bucket), row(t("acct.ns"), ns, t("acct.nsHint")), row(t("acct.region"), region), keys], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(bucket.value.trim(), t("acct.bucket")) || need(ns.value.trim(), t("acct.ns")) || need(region.value, t("acct.region")); if (miss) return { error: miss };
      return { fields: { name: b.n, kind: "s3", provider: "oci", bucket: bucket.value.trim(), namespace: ns.value.trim(), region: region.value }, summary: t("acct.atBucketRegion", { bucket: bucket.value.trim(), region: region.value }), keys: true };
    } };
  }
  if (type === "gcs") {
    const gbucket = text({ placeholder: "bucket-name", maxLength: 222 });
    const creds = pills([["ambient", t("acct.googleHere")], ["key", t("acct.saKey")]]);
    const key = secretInput(t("acct.saKeyJson"), t("acct.saHint"), { multiline: true, placeholder: "{ \"type\": \"service_account\", … }" });
    const keyNote = el("small", { className: "quiet", role: "note" });
    const keyBox = el("div", { className: "askgroup" }, ...key.view, keyNote);
    keyBox.card = key;
    const storage = classSel(GCS_CLASSES);
    const endpoint = text({ placeholder: "https://…", maxLength: 256 });
    const sync = () => {
      keyBox.hidden = creds.value() !== "key";
      const n = name.value.trim();
      keyNote.textContent = NAME.test(n) ? t("acct.envOne", { name: keyVars(n, "gcs")[0] }) : "";
    };
    creds.addEventListener("pick", sync); name.addEventListener("input", sync); sync();
    const more = el("details", {}, el("summary", {}, t("acct.more")), row(t("acct.address"), endpoint, t("acct.addressGcs")));
    return { view: [nameRow, row(t("acct.bucket"), gbucket), row(t("acct.signIn"), creds, t("acct.googleHereHint")), keyBox, ...(dest ? [row(t("acct.class"), storage, t("acct.classHint"))] : []), more], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(gbucket.value.trim(), t("acct.bucket")); if (miss) return { error: miss };
      const ambient = creds.value() === "ambient";
      const f = { name: b.n, kind: "gcs", bucket: gbucket.value.trim(), ambient_credentials: ambient };
      if (dest && storage.value) f.storage_class = storage.value;
      if (endpoint.value.trim()) f.endpoint = endpoint.value.trim();
      return { fields: f, summary: t("acct.atBucket", { bucket: f.bucket }), keys: !ambient };
    } };
  }
  if (type === "azure") {
    const account = text({ placeholder: t("acct.azEg"), maxLength: 24 });
    const container = text({ placeholder: "container-name", maxLength: 63 });
    const creds = pills([["key", t("acct.azKey")], ["sas", t("acct.sas")], ["ambient", t("acct.azHere")]]);
    const accountKey = secretInput(t("acct.azKeyLabel"), t("acct.azKeyHint"));
    const sasToken = secretInput(t("acct.sasLabel"), t("acct.sasHint"), { placeholder: "sv=…&sig=…" });
    const keyNote = el("small", { className: "quiet", role: "note" });
    const keyBox = el("div", { className: "askgroup" });
    const endpoint = text({ placeholder: "https://…", maxLength: 256 });
    const sync = () => {
      const c = creds.value();
      keyBox.card = c === "sas" ? sasToken : accountKey;
      keyBox.replaceChildren(...keyBox.card.view, keyNote);
      keyBox.hidden = c === "ambient";
      const n = name.value.trim();
      keyNote.textContent = NAME.test(n) ? t("acct.envOne", { name: keyVars(n, "azure", c === "sas")[0] }) : "";
    };
    creds.addEventListener("pick", sync); name.addEventListener("input", sync); sync();
    const more = el("details", {}, el("summary", {}, t("acct.more")), row(t("acct.address"), endpoint, t("acct.addressAzure")));
    return { view: [nameRow, row(t("acct.az"), account), row(t("acct.container"), container), row(t("acct.signIn"), creds), keyBox, more], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(account.value.trim(), t("acct.az")) || need(container.value.trim(), t("acct.container")); if (miss) return { error: miss };
      if (!/^[a-z0-9]{3,24}$/.test(account.value.trim())) return { error: t("acct.azRule") };
      const c = creds.value();
      const f = { name: b.n, kind: "azure", account: account.value.trim(), container: container.value.trim(), ambient_credentials: c === "ambient", sas: c === "sas" };
      if (endpoint.value.trim()) f.endpoint = endpoint.value.trim();
      return { fields: f, summary: `${f.account}/${f.container}`, keys: c !== "ambient" };
    } };
  }
  // other S3-compatible
  const endpoint = text({ placeholder: "https://s3.example.com", maxLength: 256 });
  const region = text({ placeholder: t("acct.regionEg"), maxLength: 40 });
  return { view: [nameRow, row(t("acct.bucket"), bucket), row(t("acct.endpoint"), endpoint), row(t("acct.regionOpt"), region, t("acct.regionHint")), keys], read: () => {
    const b = base(); if (b.error) return b;
    const miss = need(bucket.value.trim(), t("acct.bucket")) || need(endpoint.value.trim(), t("acct.endpoint")); if (miss) return { error: miss };
    const f = { name: b.n, kind: "s3", provider: "other", bucket: bucket.value.trim(), endpoint: endpoint.value.trim() };
    if (region.value.trim()) f.region = region.value.trim();
    return { fields: f, summary: t("acct.atBucketAddress", { bucket: f.bucket, address: f.endpoint }), keys: true };
  } };
}

// Signs the typed Google account in through Swytchcode's connect and waits for it (10 min).
async function connectGoogle(side, email, out) {
  const other = S.accounts[side === "source" ? "dest" : "source"];
  if (other?.email?.toLowerCase() === email.toLowerCase()) throw new Error(t("acct.same"));
  if (S.accounts[side]?.email?.toLowerCase() === email.toLowerCase()) return;
  if (S.accounts[side]) await quiet("disconnect", { account: side });
  S.accounts[side] = null;
  // The raw error can carry the one-time link, so only its plain meaning is shown.
  const link = await quiet("connect", { account: side }).catch(e => { throw new Error(connectionProblem(e)); });
  out.replaceChildren(link ? signInLink(link) : el("span", {}, t("acct.finish", { email })));
  const until = Date.now() + 10 * 60 * 1000;
  while (Date.now() < until) {
    await new Promise(r => setTimeout(r, 3000));
    if (!out.isConnected) throw new Error("closed");
    try { S.accounts[side] = await quiet("confirm", { account: side, email }); return; }
    catch (e) { const p = connectionProblem(e, true); if (p) throw new Error(p); }
  }
  throw new Error(t("acct.timeout"));
}

/**
 * The whole account block. `saved` is the list of saved endpoints; `fresh` offers only a new account,
 * and `email` starts it as that Google account. `type` offers only the saved accounts of that service and
 * starts a new one as that. Returns { view, submit },
 * where submit(out) does the connect or save and returns the line for the agent, or throws.
 */
export function accountField(side, saved, { fresh: newOnly = false, email = "", type: service = "" } = {}) {
  const existing = [];
  let place = null;
  if (S.accounts[side] && !newOnly && (!service || service === "google")) existing.push([`google:${S.accounts[side].email}`, `Google Drive · ${S.accounts[side].email}`]);
  for (const e of saved) if (!service || e.kind === service) existing.push([`endpoint:${e.name}`, `${typeName(e.kind)} · ${e.name}${e.bucket ? ` (${e.bucket}${e.region && e.region !== "auto" ? `, ${e.region}` : ""})` : ""}`]);

  const fresh = el("div", { className: "askgroup" });
  const type = select(t("acct.chooseType"), TYPES.map(([id, label, soon]) => [id, label, soon]));
  const typeRow = row(t("acct.type"), type);
  let current = null;
  const fields = el("div", { className: "askgroup" });
  type.onchange = () => { current = providerFields(type.value, side); fields.replaceChildren(...current.view); };
  fresh.append(typeRow, fields);
  if (email || service) { type.value = email ? "google" : service; type.onchange(); }
  if (email) current.email.value = email;

  let mode = null, pick = null;
  const view = el("div", { className: "askgroup" });
  if (existing.length) {
    mode = pills([["existing", t("acct.useExisting")], ["new", t("acct.setUpNew")]]);
    pick = existing.length <= 3 ? pills(existing) : select(t("acct.chooseOne"), existing);
    const pickRow = row(t("acct.existing"), pick);
    const sync = () => { pickRow.hidden = mode.value() !== "existing"; fresh.hidden = mode.value() !== "new"; };
    mode.addEventListener("pick", sync); sync();
    view.append(mode, pickRow, fresh);
  } else view.append(fresh);

  const submit = async out => {
    if (mode?.value() === "existing") {
      const v = typeof pick.value === "function" ? pick.value() : pick.value;
      if (!v) throw new Error(t("acct.pickOne"));
      return t("acct.sentExisting", { account: existing.find(e => e[0] === v)[1] });
    }
    if (!current) throw new Error(t("acct.pickType"));
    const r = current.read();
    if (r.error) throw new Error(r.error);
    if (current.google) {
      await connectGoogle(side, r.email, out);
      place = { kind: "google_drive", account: S.accounts[side]?.email ?? r.email };
      return t("acct.sentGoogle", { email: r.email });
    }
    const card = r.keys ? current.view.find(v => v.card)?.card : null;
    const bad = card?.check();
    if (bad) throw new Error(bad);
    const res = await quiet("save_endpoint", { fields: r.fields, role: side });
    place = { kind: "endpoint", name: res.saved.name };
    const notes = [];
    const typed = card?.value();
    if (typed) {
      await quiet("save_endpoint_keys", { name: res.saved.name, keyId: typed.keyId, secret: typed.secret });
      card.clear();
      notes.push(t("acct.noteKeychain"));
    } else if (r.keys) notes.push(t("acct.noteEnv", { vars: res.saved.key_vars.join(", ") }));
    if (res.approved === false) notes.push(t("acct.noteNotAllowed"));
    return `${typeName(type.value)} · ${res.saved.name} (${r.summary}), saved${notes.length ? `; ${notes.join("; ")}` : ""}`;
  };
  /** What submit() connected or saved, as a place in the migration spec. */
  return { view, submit, place: () => place };
}
