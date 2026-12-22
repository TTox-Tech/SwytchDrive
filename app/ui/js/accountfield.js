// Account A or B inside the agent's form: use what already exists, or set up a new one. A new
// account starts with its type, then shows that provider's standard settings. Google connects
// through Google's own sign-in; storage is saved as an endpoint file (no keys, ever).
import { el, quiet, signInLink, connectionProblem } from "./ui.js";
import { S } from "./state.js";
import { keyInputs, secretInput } from "./keycard.js";
import { AWS_REGIONS, OCI_REGIONS, AWS_CLASSES, R2_CLASSES, GCS_CLASSES, TYPES, typeName, keyVars } from "./providers.js";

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
  for (const [value, label, soon] of options) s.append(el("option", { value, disabled: !!soon }, soon ? `${label} (not yet)` : label));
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
  const name = text({ placeholder: "e.g. archive-eu", maxLength: 32 });
  const bucket = text({ placeholder: "bucket-name", maxLength: 63 });
  // Keys: the key card saves them in the keychain; environment variables still work.
  const card = keyInputs();
  const envNote = el("small", { className: "quiet", role: "note" });
  const keys = el("div", { className: "askgroup" }, ...card.view, envNote);
  keys.card = card;
  const showKeys = () => {
    const n = name.value.trim();
    envNote.textContent = NAME.test(n) ? `Or leave both empty and set ${keyVars(n).join(" and ")} in the environment.` : "Or leave both empty and set the key environment variables named after this account.";
  };
  name.oninput = showKeys;
  showKeys();
  const nameRow = row("Name in SwytchDrive", name, "Lowercase letters, digits and -. Used in plans and key variable names.");
  const need = (v, label) => (v ? null : `${label} is required.`);
  const base = () => {
    const n = name.value.trim();
    if (!NAME.test(n)) return { error: "Name: use 1-32 lowercase letters, digits or -." };
    return { n };
  };
  const classSel = list => select("Bucket default", list.map(c => [c, c]));

  if (type === "google") {
    const email = el("input", { type: "email", maxLength: 254, autocomplete: "off", spellcheck: false, placeholder: "name@gmail.com" });
    return { view: [row("Google account email", email, "Google's own sign-in opens for this account when you send.")], google: true,
      read: () => (EMAIL.test(email.value.trim()) ? { email: email.value.trim() } : { error: "Google account email: type a valid email." }),
      email };
  }
  if (type === "local") {
    const root = text({ placeholder: "/home/you/Archive" });
    return { view: [nameRow, row("Folder", root, "Full path on this computer.")], read: () => {
      const b = base(); if (b.error) return b;
      const r = root.value.trim();
      if (!r.startsWith("/") && !/^[A-Za-z]:\\/.test(r)) return { error: "Folder: give the full path." };
      return { fields: { name: b.n, kind: "local", root: r }, summary: `folder ${r}` };
    } };
  }
  if (type === "aws") {
    const region = select("Choose a region", AWS_REGIONS.map(([id, label]) => [id, `${label} · ${id}`]));
    const creds = pills([["env", "Access keys (environment)"], ["ambient", "This computer's AWS identity"]]);
    const profile = text({ placeholder: "default", maxLength: 64 });
    const profileRow = row("AWS profile (optional)", profile, "From your shared AWS config. Leave empty for the default identity.");
    const endpoint = text({ placeholder: "https://…", maxLength: 256 });
    const storage = classSel(AWS_CLASSES);
    const enc = pills([["", "Bucket default"], ["s3", "SSE-S3"], ["kms", "SSE-KMS"]]);
    const kms = text({ placeholder: "alias/my-key or key ARN", maxLength: 256 });
    const kmsRow = row("KMS key (optional)", kms, "Leave empty for the AWS-managed key.");
    const sync = () => {
      profileRow.hidden = creds.value() !== "ambient";
      keys.hidden = creds.value() === "ambient";
      kmsRow.hidden = enc.value() !== "kms";
    };
    creds.addEventListener("pick", sync); enc.addEventListener("pick", sync); sync();
    const more = el("details", {}, el("summary", {}, "More settings"), row("Custom endpoint URL (optional)", endpoint, "Only for VPC or FIPS endpoints."),
      ...(dest ? [row("Storage class", storage), row("Encryption", enc), kmsRow] : []));
    return { view: [nameRow, row("Bucket", bucket), row("Region", region), row("Credentials", creds), profileRow, keys, more], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(bucket.value.trim(), "Bucket") || need(region.value, "Region"); if (miss) return { error: miss };
      const ambient = creds.value() === "ambient";
      const f = { name: b.n, kind: "s3", provider: "aws", bucket: bucket.value.trim(), region: region.value, ambient_credentials: ambient };
      if (ambient && profile.value.trim()) f.profile = profile.value.trim();
      if (endpoint.value.trim()) f.endpoint = endpoint.value.trim();
      if (dest && storage.value) f.storage_class = storage.value;
      if (dest && enc.value()) f.encryption = { mode: enc.value(), ...(enc.value() === "kms" && kms.value.trim() ? { kms_key_id: kms.value.trim() } : {}) };
      return { fields: f, summary: `bucket ${f.bucket}, ${f.region}`, keys: !ambient };
    } };
  }
  if (type === "r2") {
    const account = text({ placeholder: "32 characters, from the Cloudflare dashboard", maxLength: 32 });
    const storage = classSel(R2_CLASSES);
    return { view: [nameRow, row("Bucket", bucket), row("Account ID", account, "R2 → Overview → Account details. Region is always auto."), ...(dest ? [row("Storage class", storage)] : []), keys], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(bucket.value.trim(), "Bucket"); if (miss) return { error: miss };
      if (!/^[0-9a-fA-F]{32}$/.test(account.value.trim())) return { error: "Account ID: 32 hex characters." };
      const f = { name: b.n, kind: "s3", provider: "r2", bucket: bucket.value.trim(), account_id: account.value.trim() };
      if (dest && storage.value) f.storage_class = storage.value;
      return { fields: f, summary: `bucket ${f.bucket}`, keys: true };
    } };
  }
  if (type === "oci") {
    const ns = text({ placeholder: "Object Storage namespace", maxLength: 64 });
    const region = select("Choose a region", OCI_REGIONS.map(r => [r, r]));
    return { view: [nameRow, row("Bucket", bucket), row("Namespace", ns, "Tenancy details → Object storage namespace."), row("Region", region), keys], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(bucket.value.trim(), "Bucket") || need(ns.value.trim(), "Namespace") || need(region.value, "Region"); if (miss) return { error: miss };
      return { fields: { name: b.n, kind: "s3", provider: "oci", bucket: bucket.value.trim(), namespace: ns.value.trim(), region: region.value }, summary: `bucket ${bucket.value.trim()}, ${region.value}`, keys: true };
    } };
  }
  if (type === "gcs") {
    const gbucket = text({ placeholder: "bucket-name", maxLength: 222 });
    const creds = pills([["ambient", "This computer's Google identity"], ["key", "Service account key"]]);
    const key = secretInput("Service account key (JSON)", "IAM → Service accounts → Keys. Paste the whole file.", { multiline: true, placeholder: "{ \"type\": \"service_account\", … }" });
    const keyNote = el("small", { className: "quiet", role: "note" });
    const keyBox = el("div", { className: "askgroup" }, ...key.view, keyNote);
    keyBox.card = key;
    const storage = classSel(GCS_CLASSES);
    const endpoint = text({ placeholder: "https://…", maxLength: 256 });
    const sync = () => {
      keyBox.hidden = creds.value() !== "key";
      const n = name.value.trim();
      keyNote.textContent = NAME.test(n) ? `Or leave it empty and set ${keyVars(n, "gcs")[0]} in the environment.` : "";
    };
    creds.addEventListener("pick", sync); name.addEventListener("input", sync); sync();
    const more = el("details", {}, el("summary", {}, "More settings"), row("Custom endpoint URL (optional)", endpoint, "Only for Private Service Connect."));
    return { view: [nameRow, row("Bucket", gbucket), row("Credentials", creds, "Workload identity, an attached service account or gcloud's application default login."), keyBox, ...(dest ? [row("Storage class", storage, "Colder classes charge for every read, and verify reads each object once.")] : []), more], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(gbucket.value.trim(), "Bucket"); if (miss) return { error: miss };
      const ambient = creds.value() === "ambient";
      const f = { name: b.n, kind: "gcs", bucket: gbucket.value.trim(), ambient_credentials: ambient };
      if (dest && storage.value) f.storage_class = storage.value;
      if (endpoint.value.trim()) f.endpoint = endpoint.value.trim();
      return { fields: f, summary: `bucket ${f.bucket}`, keys: !ambient };
    } };
  }
  if (type === "azure") {
    const account = text({ placeholder: "storage account name", maxLength: 24 });
    const container = text({ placeholder: "container-name", maxLength: 63 });
    const creds = pills([["key", "Account key"], ["sas", "SAS token"], ["ambient", "This computer's Microsoft Entra identity"]]);
    const accountKey = secretInput("Storage account key", "Storage account → Access keys → key1 or key2.");
    const sasToken = secretInput("Shared access signature", "Read, list and create on this container; it stops working when it expires.", { placeholder: "sv=…&sig=…" });
    const keyNote = el("small", { className: "quiet", role: "note" });
    const keyBox = el("div", { className: "askgroup" });
    const endpoint = text({ placeholder: "https://…", maxLength: 256 });
    const sync = () => {
      const c = creds.value();
      keyBox.card = c === "sas" ? sasToken : accountKey;
      keyBox.replaceChildren(...keyBox.card.view, keyNote);
      keyBox.hidden = c === "ambient";
      const n = name.value.trim();
      keyNote.textContent = NAME.test(n) ? `Or leave it empty and set ${keyVars(n, "azure", c === "sas")[0]} in the environment.` : "";
    };
    creds.addEventListener("pick", sync); name.addEventListener("input", sync); sync();
    const more = el("details", {}, el("summary", {}, "More settings"), row("Custom endpoint URL (optional)", endpoint, "Only for sovereign clouds or a private endpoint."));
    return { view: [nameRow, row("Storage account", account), row("Container", container), row("Credentials", creds), keyBox, more], read: () => {
      const b = base(); if (b.error) return b;
      const miss = need(account.value.trim(), "Storage account") || need(container.value.trim(), "Container"); if (miss) return { error: miss };
      if (!/^[a-z0-9]{3,24}$/.test(account.value.trim())) return { error: "Storage account: 3-24 lowercase letters and digits." };
      const c = creds.value();
      const f = { name: b.n, kind: "azure", account: account.value.trim(), container: container.value.trim(), ambient_credentials: c === "ambient", sas: c === "sas" };
      if (endpoint.value.trim()) f.endpoint = endpoint.value.trim();
      return { fields: f, summary: `${f.account}/${f.container}`, keys: c !== "ambient" };
    } };
  }
  // other S3-compatible
  const endpoint = text({ placeholder: "https://s3.example.com", maxLength: 256 });
  const region = text({ placeholder: "As your provider names it", maxLength: 40 });
  return { view: [nameRow, row("Bucket", bucket), row("Endpoint URL", endpoint), row("Region (optional)", region, "Leave empty if the service has none."), keys], read: () => {
    const b = base(); if (b.error) return b;
    const miss = need(bucket.value.trim(), "Bucket") || need(endpoint.value.trim(), "Endpoint URL"); if (miss) return { error: miss };
    const f = { name: b.n, kind: "s3", provider: "other", bucket: bucket.value.trim(), endpoint: endpoint.value.trim() };
    if (region.value.trim()) f.region = region.value.trim();
    return { fields: f, summary: `bucket ${f.bucket} at ${f.endpoint}`, keys: true };
  } };
}

// Signs the typed Google account in through Swytchcode's connect and waits for it (10 min).
async function connectGoogle(side, email, out) {
  const other = S.accounts[side === "source" ? "dest" : "source"];
  if (other?.email?.toLowerCase() === email.toLowerCase()) throw new Error("This is the same Google account as the other side.");
  if (S.accounts[side]?.email?.toLowerCase() === email.toLowerCase()) return;
  if (S.accounts[side]) await quiet("disconnect", { account: side });
  S.accounts[side] = null;
  // The raw error can carry the one-time link, so only its plain meaning is shown.
  const link = await quiet("connect", { account: side }).catch(e => { throw new Error(connectionProblem(e)); });
  out.replaceChildren(link ? signInLink(link) : el("span", {}, `Finish the Google sign-in for ${email} in your browser.`));
  const until = Date.now() + 10 * 60 * 1000;
  while (Date.now() < until) {
    await new Promise(r => setTimeout(r, 3000));
    if (!out.isConnected) throw new Error("closed");
    try { S.accounts[side] = await quiet("confirm", { account: side, email }); return; }
    catch (e) { const p = connectionProblem(e, true); if (p) throw new Error(p); }
  }
  throw new Error("Sign-in timed out. Try again.");
}

/**
 * The whole account block. `saved` is the list of saved endpoints; `fresh` offers only a new account,
 * and `email` starts it as that Google account. Returns { view, submit },
 * where submit(out) does the connect or save and returns the line for the agent, or throws.
 */
export function accountField(side, saved, { fresh: newOnly = false, email = "" } = {}) {
  const existing = [];
  let place = null;
  if (S.accounts[side] && !newOnly) existing.push([`google:${S.accounts[side].email}`, `Google Drive · ${S.accounts[side].email}`]);
  for (const e of saved) existing.push([`endpoint:${e.name}`, `${typeName(e.kind)} · ${e.name}${e.bucket ? ` (${e.bucket}${e.region && e.region !== "auto" ? `, ${e.region}` : ""})` : ""}`]);

  const fresh = el("div", { className: "askgroup" });
  const type = select("Choose a type", TYPES.map(([id, label, soon]) => [id, label, soon]));
  const typeRow = row("Account type", type);
  let current = null;
  const fields = el("div", { className: "askgroup" });
  type.onchange = () => { current = providerFields(type.value, side); fields.replaceChildren(...current.view); };
  fresh.append(typeRow, fields);
  if (email) { type.value = "google"; type.onchange(); current.email.value = email; }

  let mode = null, pick = null;
  const view = el("div", { className: "askgroup" });
  if (existing.length) {
    mode = pills([["existing", "Use existing"], ["new", "Set up new"]]);
    pick = existing.length <= 3 ? pills(existing) : select("Choose one", existing);
    const pickRow = row("Existing", pick);
    const sync = () => { pickRow.hidden = mode.value() !== "existing"; fresh.hidden = mode.value() !== "new"; };
    mode.addEventListener("pick", sync); sync();
    view.append(mode, pickRow, fresh);
  } else view.append(fresh);

  const submit = async out => {
    if (mode?.value() === "existing") {
      const v = typeof pick.value === "function" ? pick.value() : pick.value;
      if (!v) throw new Error("Choose one of the existing accounts.");
      return `${existing.find(e => e[0] === v)[1]} (existing)`;
    }
    if (!current) throw new Error("Choose an account type.");
    const r = current.read();
    if (r.error) throw new Error(r.error);
    if (current.google) {
      await connectGoogle(side, r.email, out);
      place = { kind: "google_drive", account: S.accounts[side]?.email ?? r.email };
      return `Google Drive · ${r.email} (connected)`;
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
      notes.push("keys saved in the keychain");
    } else if (r.keys) notes.push(`keys from ${res.saved.key_vars.join(" and ")}`);
    if (res.approved === false) notes.push("not yet an approved destination: allow copies to it under Accounts");
    return `${typeName(type.value)} · ${res.saved.name} (${r.summary}), saved${notes.length ? `; ${notes.join("; ")}` : ""}`;
  };
  /** What submit() connected or saved, as a place in the migration spec. */
  return { view, submit, place: () => place };
}
