// The Swytchcode workspace SwytchDrive uses. A workspace belongs to one Swytchcode account, so the
// person picks from that account's own list, or makes a new one (F-234).
import { el, confirm, quiet, say } from "./ui.js";
import { S } from "./state.js";
import { t } from "./strings.js";

const FRESH = "swytchdrive";

/** The choice as radio buttons. value() returns { name, create }, or throws what is missing. */
export function workspaceField(names, current = null) {
  const own = !names.includes(FRESH), at = names.includes(current) ? current : own ? null : FRESH;
  const name = el("input", { type: "text", value: own ? FRESH : "", maxLength: 128, autocomplete: "off", spellcheck: false, ariaLabel: t("workspace.newName") });
  const option = (value, title, note, ...more) => el("div", { className: "option" }, el("label", {},
    el("input", { type: "radio", name: "workspace", value, checked: value === (at === null ? "new" : `has:${at}`) }),
    el("span", {}, el("strong", {}, title), note ? el("small", {}, note) : null)), ...more);
  const view = el("div", { className: "options", role: "radiogroup", ariaLabel: t("settings.workspace") },
    option("new", t("workspace.new"), t("workspace.newText"), el("div", { className: "more" }, name)),
    ...names.map(n => option(`has:${n}`, n, n === current ? t("workspace.inUse") : null)));
  return { view, value: () => {
    const picked = view.querySelector("[name=workspace]:checked").value;
    if (picked !== "new") return { name: picked.slice(4), create: false };
    if (!name.value.trim()) throw t("settings.workspaceEmpty");
    return { name: name.value.trim(), create: true };
  } };
}

/** Change it from Settings. done() runs once it is set. */
export async function chooseWorkspace(done) {
  const has = await quiet("workspaces");
  const field = workspaceField(has.names, has.current);
  confirm({ title: t("settings.workspaceTitle"), text: [t("settings.workspaceText"), field.view], note: t("settings.workspaceNote"), yes: t("workspace.use"), run: async () => {
    if (S.running) throw t("settings.moveFirst");
    await quiet("change_workspace", field.value());
    say(t("settings.workspaceDone"));
    done?.();
  } });
}
