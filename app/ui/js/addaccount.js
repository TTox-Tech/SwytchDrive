// Adding an account, from Connect, Accounts or a saved pair. One dialog: what it is for, its type,
// and that type's own settings. Google signs in through its own page.
import { el, button, quiet, busy, dialog, confirm, signInLink, connectionProblem } from "./ui.js";
import { S } from "./state.js";
import { accountField } from "./accountfield.js";
import { workspaceField } from "./workspace.js";
import { problem, showProblem } from "./problem.js";
import { t } from "./strings.js";

/** `side` fixes what it is for; without one the person picks. done(place) runs once it is saved. */
export function addAccount({ side = null, email = "", done }) {
  const out = el("div", { role: "status", className: "small" });
  const body = el("div", { className: "askgroup" });
  let at = side ?? (S.accounts.source ? "dest" : "source"), field;
  const paint = () => {
    field = accountField(at, [], { fresh: true, email });
    body.replaceChildren(...(S.accounts[at] ? [el("p", { className: "quiet small" }, t("connect.replaces", { who: S.accounts[at].email }))] : []), field.view);
  };
  const use = el("select", {}, ...["source", "dest"].map(v => el("option", { value: v, selected: v === at }, t(`accounts.for.${v}`))));
  use.onchange = () => { at = use.value; paint(); };
  paint();
  const add = button(t("connect.add"), ev => busy(ev.currentTarget, async () => {
    out.textContent = "";
    try { await field.submit(out); } catch (e) {
      const text = e.message ?? String(e);
      if (text === "closed") return;
      out.replaceChildren(el("div", { className: "bad" }, problem(e)));
      if (text.startsWith(t("signin.setup"))) out.append(button(t("google.allow"), allowGoogle));
      if (text.startsWith(t("signin.noWorkspace"))) await pickWorkspace(out, () => add.click());
      return;
    }
    if (!out.isConnected) return;
    const place = field.place();
    d.close();
    done?.(place);
  }), { primary: true });
  const d = dialog({ title: t("connect.addTitle"), body: [side ? null : el("label", { className: "field" }, el("span", {}, t("accounts.usedFor")), use), body, out].filter(Boolean),
    actions: [button(t("connect.cancel"), () => d.close()), add] });
}

/** The account in use has several workspaces: choose one here, then the sign-in goes on. */
async function pickWorkspace(out, next) {
  const has = await quiet("workspaces").catch(() => null);
  if (!has) return;
  const field = workspaceField(has.names, has.current), wrong = el("div", { className: "bad", role: "status" });
  out.append(field.view, wrong, button(t("workspace.use"), ev => busy(ev.currentTarget, async () => {
    try { await quiet("change_workspace", field.value()); } catch (e) { showProblem(wrong, e); return; }
    next();
  })));
}

/** Once per workspace: the person who runs it lets SwytchDrive's Google Drive app in. */
export function allowGoogle() {
  confirm({ title: t("google.title"), text: t("google.text"), note: t("google.note"), yes: t("google.continue"), run: async out => {
    out.classList.remove("bad");
    let link;
    try { link = await quiet("operator_login"); } catch (e) { out.classList.add("bad"); throw connectionProblem(e); }
    out.replaceChildren(link ? signInLink(link) : t("google.opened"));
    return false;
  } });
}
