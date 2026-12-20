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
