import { button, busy, dialog, el, quiet, say } from "../ui.js";

// Only fill the sign-in form. Connected accounts require an explicit change.
export async function openPairs(main, fields) {
  if (main.querySelector(".accounts [aria-busy=true]")) {
    say("Finish or cancel sign-in before choosing a preset.", true);
    return;
  }
  const content = el("div", { className: "field pairbook" }, "Opening encrypted presets…");
  const modal = dialog({ title: "Drive presets", body: content });
  const current = () => main.isConnected && modal.open && content.isConnected;
  let book;
  try { book = await quiet("drive_pairs"); }
  catch { content.textContent = "Cannot open presets. Check your workspace and local key."; return; }
  if (!current()) return;
  const status = el("p", { role: "status", className: "small" });

  function use(pair) {
    if (!current()) return;
    const addresses = [pair.source, pair.dest];
    const conflict = fields.findIndex((field, i) => field.disabled && field.value.toLowerCase() !== addresses[i].toLowerCase());
    if (conflict !== -1) {
      status.textContent = "Account " + (conflict ? "B" : "A") + " differs. Close presets, choose Change account, then reopen this preset.";
      return;
    }
    fields.forEach((field, i) => {
      if (!field.disabled) {
        field.value = addresses[i];
        field.removeAttribute("aria-invalid");
        try { sessionStorage.removeItem("drive-email-" + (i ? "dest" : "source")); } catch { /* Storage disabled. */ }
      }
    });
    modal.close();
    say(fields.every(f => f.disabled) ? "Both accounts already match." : "Check the addresses and connect each missing account.");
    fields.find(f => !f.disabled)?.focus();
  }

  async function save(event, index, pair) {
    await busy(event.currentTarget, async () => {
      try {
        book = await quiet("save_drive_pair", { workspaceName: book.workspace, revision: book.revision, index, pair });
        if (current()) list("Saved locally.");
      } catch {
        status.textContent = "Could not save. Check the name and addresses, or reopen presets when no job is running.";
      }
    });
  }

  function edit(index, initial) {
    const name = el("input", { maxLength: 64, value: initial.name, autocomplete: "off" });
    const email = value => el("input", { type: "email", value, maxLength: 254, autocomplete: "off" });
    const a = email(initial.source), b = email(initial.dest);
    const field = (label, input) => el("label", { className: "field" }, label, input);
    status.textContent = "";
    content.replaceChildren(field("Preset name", name), field("Source email", a), field("Destination email", b),
      status, el("div", { className: "row" }, button("Back", () => list()), button("Save preset", event => {
        const pair = { name: name.value.trim(), source: a.value.trim(), dest: b.value.trim(), archived: false };
        if (!pair.name || book.pairs.some((p, i) => i !== index && p.name.toLowerCase() === pair.name.toLowerCase())) {
          status.textContent = "Choose a unique preset name."; return name.focus();
        }
        if (!pair.source || !pair.dest || !a.validity.valid || !b.validity.valid || pair.source.toLowerCase() === pair.dest.toLowerCase()) {
          status.textContent = "Enter two different email addresses."; return;
        }
        return save(event, index, pair);
      }, { primary: true })));
    name.focus();
  }

  function list(message = "") {
    status.textContent = message;
    content.replaceChildren(el("p", { className: "quiet" }, "Encrypted on this device · " + book.workspace +
      ". Presets fill sign-in fields only. Review each account before connecting."),
      button("New preset", () => edit(null, { name: "", source: fields[0].value, dest: fields[1].value }), { primary: true }), status);
    const archived = el("details", {}, el("summary", {}, "Archived presets"));
    book.pairs.forEach((pair, index) => {
      const toggle = button(pair.archived ? "Restore" : "Archive", event => save(event, index, { ...pair, archived: !pair.archived }));
      const actions = pair.archived ? [toggle] : [button("Use preset", () => use(pair)),
        button("Edit", () => edit(index, pair)), button("Duplicate", () => edit(null, { ...pair, name: "" })), toggle];
      (pair.archived ? archived : content).append(el("section", { className: "panel" }, el("strong", {}, pair.name),
        el("p", { className: "small" }, pair.source, " → ", pair.dest), el("div", { className: "row" }, ...actions)));
    });
    if (archived.childElementCount > 1) content.append(archived);
  }
  list();
}
