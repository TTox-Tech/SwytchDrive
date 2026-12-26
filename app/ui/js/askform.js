// The small form an agent docks above the chat box (ask_person). One question, 1-4 fields,
// each drawn with the control that fits its data. Labels and options are agent output: text only.
// Account fields (A or B) use the app's own picker: existing or new, type, then that provider's fields.
// When the agent already knows the service, the picker opens on it.
import { el, button, quiet, busy } from "./ui.js";
import { accountField } from "./accountfield.js";
import { keyInputs, secretInput } from "./keycard.js";
import { showProblem } from "./problem.js";
import { t } from "./strings.js";

const EMAIL = /^[^@\s]+@[^@\s]+$/;
let seq = 0;

function control(f, id) {
  if (f.kind === "choice" && f.options.length <= 4) {
    // A few options: one tap each, as pills.
    const box = el("div", { className: "pills", role: "radiogroup", ariaLabelledby: id });
    // Nothing is picked for the person: no silent default.
    f.options.forEach(o => box.append(el("label", {}, el("input", { type: "radio", name: id, value: o }), el("span", {}, o))));
    return { view: box, value: () => box.querySelector("input:checked")?.value ?? "", required: true };
  }
  if (f.kind === "choice") {
    const sel = el("select", { ariaLabelledby: id }, el("option", { value: "", disabled: true, selected: true }, t("ask.chooseOne")), ...f.options.map(o => el("option", { value: o }, o)));
    return { view: sel, value: () => sel.value ?? "", required: true };
  }
  if (f.kind === "multi") {
    const box = el("div", { className: "pills", role: "group", ariaLabelledby: id });
    f.options.forEach(o => box.append(el("label", {}, el("input", { type: "checkbox", value: o }), el("span", {}, o))));
    return { view: box, value: () => [...box.querySelectorAll("input:checked")].map(i => i.value).join(", ") || t("ask.none") };
  }
  if (f.kind === "toggle") {
    const input = el("input", { type: "checkbox", role: "switch", ariaLabelledby: id });
    return { view: el("label", { className: "row" }, input, el("span", {}, t("ask.yes"))), value: () => (input.checked ? t("ask.yes") : t("ask.no")) };
  }
  const input = el("input", { type: f.kind === "text" ? "text" : "email", maxLength: 254, autocomplete: "off", spellcheck: false, ariaLabelledby: id });
  return { view: input, value: () => input.value.trim(), input };
}

/** Returns the form element. onAnswer(text) gets the person's answers as one message. */
export function askForm(req, { name, onAnswer, onDismiss }) {
  const out = el("p", { role: "status", className: "small" });
  // Account fields need the saved endpoints first; they fill in when the list arrives.
  const saved = quiet("list_endpoints").catch(() => []);
  const fields = req.fields.map(f => {
    const id = `ask-${++seq}`;
    const side = { source_account: "source", dest_account: "dest" }[f.kind];
    if (side) {
      const slot = el("div", { className: "askgroup" }, el("small", { className: "quiet" }, t("ask.checking")));
      const c = { account: null };
      saved.then(list => { c.account = accountField(side, list, { type: f.options?.[0] ?? "" }); slot.replaceChildren(c.account.view); });
      return { f, c, view: el("div", { className: "askfield" }, el("span", { className: "label", id }, f.label), slot) };
    }
    if (f.kind === "endpoint_keys") {
      // The app's own card: fixed wording, masked inputs, saved locally. The agent's label is
      // shown as its question only; the answer it gets says "saved", never the keys.
      // The card fits the endpoint's type: a key pair for S3, one key file for GCS, an account
      // key or SAS token for Azure.
      const c = { card: keyInputs(), endpoint: f.options[0] };
      const box = el("div", { className: "askgroup" }, ...c.card.view);
      saved.then(list => {
        const e = list.find(x => x.name === c.endpoint);
        if (e?.kind === "gcs") c.card = secretInput(t("keys.gcsLabel"), t("keys.gcsHint"), { multiline: true });
        else if (e?.kind === "azure") c.card = e.key_vars?.[0]?.endsWith("_SAS_TOKEN") ? secretInput(t("keys.sasLabel"), t("keys.sasHint")) : secretInput(t("keys.azureKeyLabel"), t("keys.azureKeyHint"));
        box.replaceChildren(...c.card.view);
      });
      return { f, c, view: el("div", { className: "askfield keycard" }, el("span", { className: "label", id }, t("keys.for", { name: f.options[0] })), box) };
    }
    const c = control(f, id);
    return { f, c, view: el("div", { className: "askfield" }, el("span", { className: "label", id }, f.label), c.view) };
  });
  const submit = button(t("ask.send"), ev => busy(ev.currentTarget, async () => {
    for (const { f, c } of fields) {
      if (c.input && (!c.value() || (c.input.type === "email" && !EMAIL.test(c.value())))) {
        out.textContent = `${f.label}: type a valid ${c.input.type === "email" ? "email" : "answer"}.`;
        c.input.setAttribute("aria-invalid", "true");
        return c.input.focus();
      }
      c.input?.removeAttribute("aria-invalid");
      if (c.required && !c.value()) { out.textContent = `${f.label}: choose one.`; return; }
      if (c.card && (c.card.check() || !c.card.value())) { out.textContent = c.card.check() ?? t("keys.fillOrSkip", { name: c.endpoint }); return; }
    }
    const lines = [];
    try {
      for (const { f, c } of fields) {
        if (c.card) {
          const v = c.card.value();
          await quiet("save_endpoint_keys", { name: c.endpoint, keyId: v.keyId, secret: v.secret });
          c.card.clear();
          lines.push(`${f.label}: saved in this computer's keychain`);
        } else if ("account" in c) {
          if (!c.account) throw new Error(t("ask.stillChecking"));
          lines.push(`${f.label}: ${await c.account.submit(out)}`);
        } else lines.push(`${f.label}: ${c.value()}`);
      }
    } catch (e) { if (out.isConnected) e.message === "closed" ? out.replaceChildren() : showProblem(out, e); return; }
    out.textContent = "";
    onAnswer(`${req.question}\n${lines.join("\n")}`);
  }), { primary: true });
  const form = el("form", { className: "askform", ariaLabel: `${name} asks` },
    el("p", { className: "q" }, req.question), ...fields.map(x => x.view),
    el("div", { className: "actions" }, submit, button(t("ask.skip"), () => onDismiss(), { flat: true })), out);
  // An old error goes away as soon as the person changes something.
  form.addEventListener("input", () => { if (!out.querySelector("a, input, button")) out.textContent = ""; });
  form.addEventListener("change", () => { if (!out.querySelector("a, input, button")) out.textContent = ""; });
  form.onsubmit = ev => { ev.preventDefault(); submit.click(); };
  return form;
}
