// The small form an agent docks above the chat box (ask_person). One question, 1-4 fields,
// each drawn with the control that fits its data. Labels and options are agent output: text only.
// Google fields connect the typed account through Google's own sign-in before the answer is sent.
import { el, button, quiet, busy, signInLink, connectionProblem } from "./ui.js";
import { S } from "./state.js";

const EMAIL = /^[^@\s]+@[^@\s]+$/;
let seq = 0;

function control(f, id) {
  if (f.kind === "choice" && f.options.length <= 4) {
    // A few options: one tap each, as pills.
    const box = el("div", { className: "pills", role: "radiogroup", ariaLabelledby: id });
    f.options.forEach((o, i) => box.append(el("label", {}, el("input", { type: "radio", name: id, value: o, checked: i === 0 }), el("span", {}, o))));
    return { view: box, value: () => box.querySelector("input:checked")?.value ?? "" };
  }
  if (f.kind === "choice") {
    const sel = el("select", { ariaLabelledby: id }, ...f.options.map(o => el("option", { value: o }, o)));
    return { view: sel, value: () => sel.value };
  }
  if (f.kind === "multi") {
    const box = el("div", { className: "pills", role: "group", ariaLabelledby: id });
    f.options.forEach(o => box.append(el("label", {}, el("input", { type: "checkbox", value: o }), el("span", {}, o))));
    return { view: box, value: () => [...box.querySelectorAll("input:checked")].map(i => i.value).join(", ") || "None" };
  }
  if (f.kind === "toggle") {
    const input = el("input", { type: "checkbox", role: "switch", ariaLabelledby: id });
    return { view: el("label", { className: "switch" }, input, el("span", {}, "Yes")), value: () => (input.checked ? "Yes" : "No") };
  }
  const google = f.kind === "google_source" || f.kind === "google_dest";
  const side = f.kind === "google_dest" ? "dest" : "source";
  const input = el("input", { type: f.kind === "text" ? "text" : "email", maxLength: 254, autocomplete: "off", spellcheck: false, ariaLabelledby: id,
    value: google ? (S.accounts[side]?.email ?? "") : "", placeholder: google ? "name@gmail.com" : "" });
  return { view: input, value: () => input.value.trim(), input, google: google ? side : null };
}

// Signs the typed account in through Swytchcode's Google connect and waits for it (10 min).
async function connectGoogle(side, email, out) {
  const link = await quiet("connect", { account: side });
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

/** Returns the form element. onAnswer(text) gets the person's answers as one message. */
export function askForm(req, { name, onAnswer, onDismiss }) {
  const out = el("p", { role: "status", className: "small" });
  const fields = req.fields.map(f => {
    const id = `ask-${++seq}`;
    const c = control(f, id);
    return { f, c, view: el("div", { className: "askfield" }, el("span", { className: "label", id }, f.label), c.view) };
  });
  const submit = button("Send answer", ev => busy(ev.currentTarget, async () => {
    for (const { f, c } of fields) {
      if ((c.input && !c.value()) || (c.input?.type === "email" && !EMAIL.test(c.value()))) {
        out.textContent = `${f.label}: type a valid ${c.input.type === "email" ? "email" : "answer"}.`;
        c.input.setAttribute("aria-invalid", "true");
        return c.input.focus();
      }
      c.input?.removeAttribute("aria-invalid");
    }
    const a = fields.find(x => x.c.google === "source"), b = fields.find(x => x.c.google === "dest");
    if (a && b && a.c.value().toLowerCase() === b.c.value().toLowerCase()) { out.textContent = "Source and destination are the same Google account."; return; }
    try {
      for (const { c } of fields) {
        if (!c.google) continue;
        if (S.accounts[c.google]?.email?.toLowerCase() === c.value().toLowerCase()) continue;
        if (S.accounts[c.google]) await quiet("disconnect", { account: c.google });
        S.accounts[c.google] = null;
        await connectGoogle(c.google, c.value(), out);
      }
    } catch (e) { if (out.isConnected) out.textContent = e.message === "closed" ? "" : String(e.message ?? e); return; }
    const lines = fields.map(({ f, c }) => `${f.label}: ${c.value()}${c.google ? " (connected)" : ""}`);
    onAnswer(`${req.question}\n${lines.join("\n")}`);
  }), { primary: true });
  const form = el("form", { className: "askform", ariaLabel: `${name} asks` },
    el("p", { className: "q" }, req.question), ...fields.map(x => x.view),
    el("div", { className: "actions" }, submit, button("Skip", () => onDismiss(), { flat: true })), out);
  form.onsubmit = ev => { ev.preventDefault(); submit.click(); };
  return form;
}
