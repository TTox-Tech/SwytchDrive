// 9. Settings & policies. Policies are read-only here: Swytchcode enforces them, the app can't loosen them.
import { el, button, chip, call, quiet, busy, head, notice, signInLink, connectionProblem } from "../ui.js";
import { swytchcodeAccount } from "../account.js";
import { S, setAssistant } from "../state.js";
import { gatewayCheck } from "../gateway.js";
import { offerFreshStart } from "../fresh.js";
import { go } from "../app.js";

let tab = "connections";
const EFFECT = { ALLOW: "ok", BLOCK: "bad", "REQUIRES APPROVAL": "pending" };

export default {
  hint: "Save applies to local preferences only.",
  async render(main, opts = {}) {
    if (opts.tab) tab = opts.tab;
    const rerender = () => go("settings", { focus: false });
    const out = el("p", { role: "status", className: "quiet" });
    let save = () => (out.textContent = "Nothing to save on this tab.");
    const saveBtn = button("Save changes", () => save(), { primary: true });
    main.append(head("Settings & policies", null, null, saveBtn), out);
    main.append(el("div", { className: "tabset", role: "group", ariaLabel: "Settings section" },
      ...[["connections", "Connections"], ["rules", "Policies"], ["assistant", "Assistant"], ["local", "Local data"]].map(([id, label]) => {
        const b = el("button", { type: "button", ariaPressed: String(tab === id) }, label);
        b.onclick = () => { tab = id; rerender(); };
        return b;
      })));

    if (tab === "connections") {
      const d = S.doctor = await quiet("doctor").catch(() => S.doctor ?? {});
      const info = await quiet("settings_info").catch(() => null);
      const account = swytchcodeAccount(out);
      const guard = () => { if (S.running) { out.textContent = "Stop the active move first."; return true; } return false; };
      // A pasted key replaces the saved one only after setup checks it against the tenant.
      save = async () => {
        const token = account.key.value.trim();
        if (!token) { out.textContent = "Nothing to save. Paste a key to replace the saved one."; return; }
        if (guard()) return;
        account.key.value = "";
        try { await quiet("setup", { token, workspaceName: null }); await account.refresh(); out.textContent = "API key checked and saved."; }
        catch (e) { out.textContent = String(e).startsWith("Policy pack differs.") ? "The installed policy pack differs. Open Setup to replace it with a backup." : "Key not saved. " + String(e); }
      };

      const wsNow = el("code", { className: "grow" }, d?.workspace || "CLI default");
      const wsName = el("input", { id: "workspace-name", maxLength: 128, autocomplete: "off", placeholder: "Existing workspace name", ariaLabel: "Swytchcode workspace" });
      const useWorkspace = button("Use this workspace", ev => busy(ev.currentTarget, async () => {
        if (guard()) return;
        if (!wsName.value.trim()) { out.textContent = "Type the name of an existing Swytchcode workspace."; return; }
        out.textContent = "Switching workspace and installing methods and policies there…";
        try { await quiet("change_workspace", { name: wsName.value }); wsNow.textContent = wsName.value.trim(); wsName.value = ""; out.textContent = "Workspace changed."; }
        catch (e) { out.textContent = String(e); }
      }));

      const operator = el("div", { role: "status", className: "small" });
      const driveApp = el("details", {}, el("summary", {}, "Google Drive app (workspace owner only)"),
        el("p", { className: "small" }, "Only for the person who runs the Swytchcode workspace: it authorizes the workspace's own Google Drive app once. Your own Google accounts are connected on Connect or in chat."),
        button("Start Drive app authorization", ev => busy(ev.currentTarget, async () => {
          if (!d?.configured) { operator.textContent = "Finish setup first."; return; }
          operator.textContent = "Requesting a single-use link…";
          try {
            const url = await quiet("operator_login");
            operator.replaceChildren(url ? signInLink(url) : el("p", {}, "Sent to your browser. Complete the authorization there."));
          } catch (err) { operator.textContent = connectionProblem(err); }
        })), operator);

      const device = el("details", {}, el("summary", {}, "Device details"),
        el("dl", {},
          el("div", {}, el("dt", {}, d?.demo ? "Container" : "Device"), el("dd", {}, d?.runtime ?? "Unknown")),
          el("div", {}, el("dt", {}, "Swytchcode CLI"), el("dd", {}, el("code", {}, d?.cli ?? "Not found"))),
          el("div", {}, el("dt", {}, "Drive methods"), el("dd", {}, `${d?.missing ?? "Unknown"} missing · setup ${d?.configured ? "ready" : "incomplete"}`)),
          ...(d?.demo ? [el("div", {}, el("dt", {}, "Sign-in links"), el("dd", {}, d.manual_login ? "Open each private link once in your browser." : d.relay ? "Opened through swytchdrive-demo." : "Open the private link on your desktop."))] : [])));

      main.append(el("div", { className: "box" }, el("dl", { style: "padding:0 20px" },
        el("div", {}, el("dt", {}, "Swytchcode account"), el("dd", {}, account.view)),
        el("div", {}, el("dt", {}, "Workspace"), el("dd", {},
          el("div", { className: "row" }, wsNow, wsName, useWorkspace),
          el("small", {}, "Pick another existing workspace. Methods and policies are installed there; a different policy pack is never replaced silently."))),
        el("div", {}, el("dt", {}, "Project folder"), el("dd", {}, el("code", {}, info?.project ?? "Unavailable"),
          el("small", {}, " Set SWYTCHDRIVE_HOME before starting the app to keep everything in another folder."))),
        el("div", {}, el("dt", {}, "Google accounts"), el("dd", { className: "row" }, el("span", { className: "grow quiet" }, "Sign both accounts out of SwytchDrive, for a new person or a new session."), button("Start fresh", async ev => busy(ev.currentTarget, async () => {
          if (guard()) return;
          S.accounts = await quiet("accounts").catch(() => S.accounts);
          offerFreshStart({ onDone: (fresh, signedOut) => {
            if (signedOut) go("setup");
            else if (fresh) out.textContent = "Both Google accounts are signed out. Connect new ones on Connect.";
          } });
        })))),
        el("div", {}, el("dt", {}, "More"), el("dd", {}, driveApp, device)),
        el("div", {}, el("dt", {}, "Local execution"), el("dd", {}, "Moves run in this app on this device. Every Google call goes through Swytchcode.")))));
    }

    if (tab === "rules") {
      main.append(notice("Draft and test new local rules with sample data.", "", button("Open Policy Studio", () => go("studio"))));
      const rules = await call("rules").catch(() => []);
      if (!rules.length) { main.append(notice("Cannot display the bundled policies.", "error", button("Check connection", () => { tab = "connections"; rerender(); }))); return; }
      main.append(el("div", { className: "box" },
        el("div", { className: "boxhead" }, el("h2", { className: "row" }, el("span", { className: "label" }, "Bundled policies"), `${rules.length} policies`), el("span", { className: "sub" }, "Installed into SwytchDrive's Swytchcode project at setup")),
        ...rules.map(r => el("div", { className: "rule" },
          el("div", {}, chip(EFFECT[r.effect] ?? "info", r.effect)),
          el("div", {}, el("p", {}, r.text || r.id), el("code", {}, `${r.id} · ${r.targets.join(", ")}`))))));
      main.append(notice("This preview shows the bundled template. Workspace policies may differ. Check Swytchcode before migrating.", ""));
    }

    if (tab === "assistant") {
      const choices = [["none", "None"], ["hermes", "Hermes"], ["openclaw", "OpenClaw"]].map(([v, l]) => el("label", {}, el("input", { type: "radio", name: "assistant-pick", value: v, checked: S.assistant === v }), l));
      const pick = { get value() { return choices.map(c => c.firstChild).find(r => r.checked)?.value ?? "none"; } };
      const picker = el("div", { className: "radios", role: "radiogroup", ariaLabel: "Assistant" }, ...choices);
      const key = el("input", { type: "password", autocomplete: "off", placeholder: "API key (saved in your OS keychain)", ariaLabel: "Assistant API key" });
      const gateway = gatewayCheck(key);
      const sync = () => gateway.select(pick.value);
      choices.forEach(c => (c.firstChild.onchange = sync));
      sync();
      main.append(el("div", { className: "box" }, el("dl", { style: "padding:0 20px" },
        el("div", {}, el("dt", {}, "Assistant"), el("dd", {}, picker, gateway.field)),
        el("div", {}, el("dt", {}, "What it sees"), el("dd", {}, "Selection shares your request, names, temporary references, folder hierarchy and sizes. Chat shares recent messages, including check results, job counts and rule status. Drafting sends your instructions. Keep secrets out of prompts.")),
        el("div", {}, el("dt", {}, "What it can do"), el("dd", {}, "Hermes can check both accounts and preview copying all of A from chat. Both assistants can propose selections. You review and start any move separately.")))));
      save = async () => {
        const which = pick.value;
        if (which !== "none" && key.value.trim()) await call("save_agent_key", { which, key: key.value });
        if (pick.value !== which) return;
        if (which !== "none") { await gateway.refresh(); gateway.ensureRunning(); }
        key.value = "";
        setAssistant(pick.value);
        out.textContent = "Local preferences saved.";
      };
    }

    if (tab === "local") {
      const info = await quiet("settings_info").catch(() => null);
      main.append(el("div", { className: "box" }, el("dl", { style: "padding:0 20px" },
        el("div", {}, el("dt", {}, "Local records"), el("dd", {}, el("code", {}, info?.data_dir ?? "Unavailable"))),
        el("div", {}, el("dt", {}, "Encryption"), el("dd", {}, "Scan, plan and journal are encrypted with a key kept in your OS keychain.")),
        el("div", {}, el("dt", {}, "Phone approvals"), el("dd", { className: "row" }, info?.telegram ? chip("ok", "Telegram on") : chip("quiet", "Off"), el("code", { className: "quiet" }, "swytchdrive approvals telegram"))),
        el("div", {}, el("dt", {}, "Motion"), el("dd", {}, "Follows your system's reduced-motion setting.")))));
    }
  },
};
