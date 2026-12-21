// The key card (SE-4): an access key pair typed into the app goes straight to this computer's
// keychain. Nothing here is sent to the agent, saved in a chat or shown again.
import { el } from "./ui.js";

let seq = 0;

/** Two masked inputs. value() is null when both are empty; check() names what is missing. */
export function keyInputs() {
  const mk = (label, hint) => {
    const id = `key-${++seq}`;
    const input = el("input", { id, type: "password", autocomplete: "off", spellcheck: false, maxLength: 256, ariaDescribedby: `${id}-h` });
    return { input, view: el("div", { className: "askfield" }, el("label", { htmlFor: id, className: "label" }, label), input, el("small", { id: `${id}-h`, className: "quiet" }, hint)) };
  };
  const id = mk("Access key ID", "From your provider's console: the public half.");
  const secret = mk("Secret access key", "Shown once when the key was made.");
  const note = el("p", { className: "quiet small", role: "note" }, "Saved in this computer's keychain. Never sent to the agent or kept in the chat.");
  return {
    view: [id.view, secret.view, note],
    value: () => (id.input.value.trim() || secret.input.value.trim() ? { keyId: id.input.value.trim(), secret: secret.input.value.trim() } : null),
    check() {
      const v = this.value();
      if (v && (!v.keyId || !v.secret)) return "Enter both the access key ID and the secret access key, or neither.";
      return null;
    },
    clear: () => { id.input.value = ""; secret.input.value = ""; },
  };
}

/**
 * One masked secret, for account types that take a single one: a Google service account key file
 * (JSON, pasted whole), an Azure account key or a SAS token. Same shape as keyInputs(), with an
 * empty keyId, so the same command saves it.
 */
export function secretInput(label, hint, { multiline = false, placeholder = "" } = {}) {
  const id = `key-${++seq}`;
  // A textarea can't be type=password; the key file is masked with CSS until focused.
  const input = multiline
    ? el("textarea", { id, rows: 4, autocomplete: "off", spellcheck: false, maxLength: 16384, placeholder, className: "secret", ariaDescribedby: `${id}-h` })
    : el("input", { id, type: "password", autocomplete: "off", spellcheck: false, maxLength: 4096, placeholder, ariaDescribedby: `${id}-h` });
  const note = el("p", { className: "quiet small", role: "note" }, "Saved in this computer's keychain. Never sent to the agent or kept in the chat.");
  return {
    view: [el("div", { className: "askfield" }, el("label", { htmlFor: id, className: "label" }, label), input, el("small", { id: `${id}-h`, className: "quiet" }, hint)), note],
    value: () => (input.value.trim() ? { keyId: "", secret: input.value.trim() } : null),
    check: () => null,
    clear: () => { input.value = ""; },
  };
}
