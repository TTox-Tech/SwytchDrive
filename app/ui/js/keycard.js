// The key card (SE-4): an access key pair typed into the app goes straight to this computer's
// keychain. Nothing here is sent to the agent, saved in a chat or shown again.
import { el } from "./ui.js";
import { t } from "./strings.js";

let seq = 0;

/** Two masked inputs. value() is null when both are empty; check() names what is missing. */
export function keyInputs() {
  const mk = (label, hint) => {
    const id = `key-${++seq}`;
    const input = el("input", { id, type: "password", autocomplete: "off", spellcheck: false, maxLength: 256, ariaDescribedby: `${id}-h` });
    return { input, view: el("div", { className: "askfield" }, el("label", { htmlFor: id, className: "label" }, label), input, el("small", { id: `${id}-h`, className: "quiet" }, hint)) };
  };
  const id = mk(t("keys.accessKeyId"), t("keys.accessKeyIdHint"));
  const secret = mk(t("keys.secretKey"), t("keys.secretKeyHint"));
  const note = el("p", { className: "quiet small", role: "note" }, t("keys.saved"));
  return {
    view: [id.view, secret.view, note],
    value: () => (id.input.value.trim() || secret.input.value.trim() ? { keyId: id.input.value.trim(), secret: secret.input.value.trim() } : null),
    check() {
      const v = this.value();
      if (v && (!v.keyId || !v.secret)) return t("keys.bothOrNeither");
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
  const note = el("p", { className: "quiet small", role: "note" }, t("keys.saved"));
  return {
    view: [el("div", { className: "askfield" }, el("label", { htmlFor: id, className: "label" }, label), input, el("small", { id: `${id}-h`, className: "quiet" }, hint)), note],
    value: () => (input.value.trim() ? { keyId: "", secret: input.value.trim() } : null),
    check: () => null,
    clear: () => { input.value = ""; },
  };
}
