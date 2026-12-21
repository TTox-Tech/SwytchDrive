// 9. Settings. One list of categories on the left, one category on the right. Policies are
// read-only here: Swytchcode enforces them, the app can't loosen them.
import { $, el, button, chip, call, quiet, busy, head, notice, signInLink, connectionProblem } from "../ui.js";
import { swytchcodeAccount } from "../account.js";
import { S, setAssistant } from "../state.js";
import { gatewayCheck, privateNamesSwitch, seesLine } from "../gateway.js";
import { offerFreshStart } from "../fresh.js";
import { go, SHORTCUTS } from "../app.js";
import { t, plural } from "../strings.js";
import { keyInputs, secretInput } from "../keycard.js";

// [id, label, one-line summary]. Grouped so the list reads like the app: who you are, the agent,
// the rules, then this device.
const GROUPS = [
  ["Accounts", [["account", "Swytchcode account", "Sign-in, API key and workspace"], ["google", "Google accounts", "Signed-in accounts and the workspace Drive app"], ["storage", t("storage.label"), t("storage.sub")]]],
  ["Agent & governance", [["agent", "Agent", "Provider, mode and what it may see"], ["policies", "Policies", "Rules every Swytchcode call is checked against"], ["approvals", "Approvals", "Where held moves are approved"]]],
  ["This device", [["data", "Data & privacy", "Local records and encryption"], ["device", "Device", "Runtime, Swytchcode CLI and shortcuts"]]],
];
const SECTIONS = new Map(GROUPS.flatMap(([, items]) => items.map(([id, label, sub]) => [id, { label, sub }])));
// Older links still open the right category.
const ALIAS = { connections: "account", rules: "policies", assistant: "agent", local: "data" };
const EFFECT = { ALLOW: "ok", BLOCK: "bad", "REQUIRES APPROVAL": "pending" };
let section = "account";

const rows = (...items) => el("div", { className: "box" }, el("dl", { className: "rows" }, ...items));
const item = (label, ...value) => el("div", {}, el("dt", {}, label), el("dd", {}, ...value));

export default {
  hint: "Changes apply to this device only. Policies are enforced by Swytchcode.",
  async render(main, opts = {}) {
    if (opts.tab) section = ALIAS[opts.tab] ?? (SECTIONS.has(opts.tab) ? opts.tab : section);
    const rerender = () => go("settings", { focus: false });
    const guard = out => { if (S.running) { out.textContent = "Stop the active move first."; return true; } return false; };

    const list = el("nav", { className: "setnav", ariaLabel: "Settings categories" });
    for (const [group, items] of GROUPS) {
      list.append(el("p", { className: "sect" }, group));
      for (const [id, label] of items) {
        const b = el("button", { type: "button", className: "flat", ariaCurrent: id === section ? "page" : null }, label);
        b.onclick = () => { section = id; rerender(); };
        list.append(b);
      }
    }
    const { label, sub } = SECTIONS.get(section);
    const body = el("section", { className: "setbody", ariaLabelledby: "set-title" },
      el("header", {}, el("h2", { id: "set-title" }, label), el("p", { className: "quiet small" }, sub)));
    main.append(head("Settings"), el("div", { className: "settings" }, list, body));
    // A category with something to save gets its own Save, next to what it saves.
    const out = el("p", { role: "status", className: "quiet small" });
    const footer = save => el("div", { className: "setfoot" }, out, button("Save", ev => busy(ev.currentTarget, save), { primary: true }));

    if (section === "account") {
      const d = S.doctor = await quiet("doctor").catch(() => S.doctor ?? {});
      const info = await quiet("settings_info").catch(() => null);
      const account = swytchcodeAccount(out);
      // A pasted key replaces the saved one only after setup checks it against the tenant.
      const save = async () => {
        const token = account.key.value.trim();
        if (!token) { out.textContent = "Nothing to save. Paste a key to replace the saved one."; return; }
        if (guard(out)) return;
        account.key.value = "";
        try { await quiet("setup", { token, workspaceName: null }); await account.refresh(); out.textContent = "API key checked and saved."; }
        catch (e) { out.textContent = String(e).startsWith("Policy pack differs.") ? "The installed policy pack differs. Open Setup to replace it with a backup." : "Key not saved. " + String(e); }
      };
      const wsNow = el("code", {}, d?.workspace || "CLI default");
      const wsName = el("input", { id: "workspace-name", maxLength: 128, autocomplete: "off", placeholder: "Existing workspace name", ariaLabel: "Swytchcode workspace" });
      const useWorkspace = button("Use this workspace", ev => busy(ev.currentTarget, async () => {
        if (guard(out)) return;
        if (!wsName.value.trim()) { out.textContent = "Type the name of an existing Swytchcode workspace."; return; }
        out.textContent = "Switching workspace and installing methods and policies there…";
        try { await quiet("change_workspace", { name: wsName.value }); wsNow.textContent = wsName.value.trim(); wsName.value = ""; out.textContent = "Workspace changed."; }
        catch (e) { out.textContent = String(e); }
      }));
      body.append(rows(
        item("Account", account.view),
        item("Workspace", el("div", { className: "row" }, wsNow),
          el("div", { className: "row" }, wsName, useWorkspace),
          el("small", {}, "Methods and policies are installed in the workspace you pick. A different policy pack is never replaced silently.")),
        item("Project folder", el("code", {}, info?.project ?? "Unavailable"),
          el("small", {}, "Set SWYTCHDRIVE_HOME before starting the app to keep everything in another folder."))),
        footer(save));
    }

    if (section === "google") {
      const d = S.doctor ?? {};
      const operator = el("div", { role: "status", className: "small" });
      body.append(rows(
        item("Signed in", el("div", { className: "row" },
          el("div", { className: "grow" }, ...(S.accounts.source || S.accounts.dest
            ? [["A", S.accounts.source], ["B", S.accounts.dest]].map(([k, a]) => el("div", { className: "row" }, el("span", { className: "label" }, k), a ? el("span", {}, a.email) : el("span", { className: "quiet" }, "Not connected")))
            : [el("span", { className: "quiet" }, "No Google accounts connected")])),
          button("Start fresh", ev => busy(ev.currentTarget, async () => {
            if (guard(out)) return;
            S.accounts = await quiet("accounts").catch(() => S.accounts);
            offerFreshStart({ onDone: (fresh, signedOut) => {
              if (signedOut) go("setup");
              else if (fresh) out.textContent = "Both Google accounts are signed out. Connect new ones on Connect.";
            } });
          }))),
          el("small", {}, "Signs both accounts out of SwytchDrive, for a new person or a new session. Accounts are connected on Connect or in chat.")),
        item("Workspace Drive app", el("details", {}, el("summary", {}, "Google Drive app (workspace owner only)"),
          el("p", { className: "small" }, "Only for the person who runs the Swytchcode workspace: it authorizes the workspace's own Google Drive app once."),
          button("Start Drive app authorization", ev => busy(ev.currentTarget, async () => {
            if (!d?.configured) { operator.textContent = "Finish setup first."; return; }
            operator.textContent = "Requesting a single-use link…";
            try {
              const url = await quiet("operator_login");
              operator.replaceChildren(url ? signInLink(url) : el("p", {}, "Sent to your browser. Complete the authorization there."));
            } catch (err) { operator.textContent = connectionProblem(err); }
          })), operator))), out);
    }

    if (section === "storage") {
      // UX-7: endpoints are managed here, not with terminal commands.
      const said = el("p", { role: "status", className: "quiet small", id: "storage-said" });
      const list = await quiet("list_endpoints").catch(() => []);
      if (!list.length) { body.append(notice(t("storage.none")), said); return; }
      const keys = e => !e.key_vars?.length ? t("storage.keysNone") : e.keys_saved ? t("storage.keysSaved") : t("storage.keysMissing");
      const where = e => [e.bucket, e.region].filter(Boolean).join(" · ") || "—";
      const actions = e => {
        const box = el("div", { className: "row" });
        const test = button(t("storage.test"), ev => busy(ev.currentTarget, async () => {
          said.textContent = t("storage.testing", { name: e.name });
          try {
            const r = await call("endpoint_test", { name: e.name });
            said.textContent = plural("storage.tested", r.listed, { name: e.name, n: r.listed, more: r.more ? "+" : "", read: r.read_ok ? t("storage.readOk") : t("storage.readNone") });
          } catch (err) { said.textContent = String(err); }
        }));
        const dest = button(e.approved ? t("storage.unapprove") : t("storage.approve"), ev => busy(ev.currentTarget, async () => {
          const approve = !e.approved;
          try {
            await call("endpoint_destination", { name: e.name, approved: approve });
            sessionStorage.setItem("storage-said", t(approve ? "storage.nowApproved" : "storage.nowUnapproved", { name: e.name }));
            rerender();
          } catch (err) { said.textContent = String(err); }
        }));
        const forget = button(t("storage.forget"), () => {
          // Asked in place, no dialog: the row turns into the question.
          box.replaceChildren(el("span", { className: "small" }, t("storage.forgetConfirm", { name: e.name })),
            button(t("storage.forgetYes", { name: e.name }), ev => busy(ev.currentTarget, async () => {
              try {
                await call("endpoint_remove", { name: e.name });
                sessionStorage.setItem("storage-said", t("storage.forgotten", { name: e.name }));
                rerender();
              } catch (err) { said.textContent = String(err); box.replaceChildren(test, dest, forget); }
            })),
            button(t("storage.cancel"), () => box.replaceChildren(test, dest, forget), { flat: true }));
          box.querySelector("button")?.focus();
        }, { flat: true });
        box.append(test, dest, forget);
        if (e.key_vars?.length) box.append(keysButton(e));
        return box;
      };
      // Keys for an endpoint: typed here straight into the keychain (SE-4), or forgotten.
      const keysButton = e => button(e.keys_saved ? t("storage.replaceKeys") : t("storage.addKeys"), ev => {
        const card = ev.currentTarget.closest("article");
        if (card.querySelector(".keyform")) return;
        const single = e.key_vars.length === 1;
        const sas = e.key_vars[0]?.endsWith("_SAS_TOKEN");
        const form = single
          ? (e.kind === "gcs" ? secretInput(t("keys.gcsLabel"), t("keys.gcsHint"), { multiline: true })
            : sas ? secretInput(t("keys.sasLabel"), t("keys.sasHint")) : secretInput(t("keys.azureKeyLabel"), t("keys.azureKeyHint")))
          : keyInputs();
        const msg = el("p", { role: "status", className: "small" });
        const close = () => wrap.remove();
        const wrap = el("div", { className: "keyform" }, el("p", { className: "small" }, t("keys.for", { name: e.name })), ...form.view, msg,
          el("div", { className: "row" },
            button(t("storage.saveKeys"), ev2 => busy(ev2.currentTarget, async () => {
              const v = form.value(), bad = form.check();
              if (bad || !v) { msg.textContent = bad ?? t("storage.keysEmpty"); return; }
              try {
                await call("save_endpoint_keys", { name: e.name, keyId: v.keyId, secret: v.secret });
                form.clear();
                sessionStorage.setItem("storage-said", t("storage.keysStored", { name: e.name }));
                rerender();
              } catch (err) { form.clear(); msg.textContent = String(err); }
            }), { primary: true }),
            ...(e.keys_saved ? [button(t("storage.forgetKeys"), ev2 => busy(ev2.currentTarget, async () => {
              try {
                await call("forget_endpoint_keys", { name: e.name });
                sessionStorage.setItem("storage-said", t("storage.keysForgotten", { name: e.name }));
                rerender();
              } catch (err) { msg.textContent = String(err); }
            }))] : []),
            button(t("storage.cancel"), close, { flat: true })));
        card.append(wrap);
        wrap.querySelector("input, textarea")?.focus();
      });
      // One card per endpoint: a table with three buttons a row did not fit beside the chat.
      body.append(el("div", { className: "endpoints" }, ...list.map(e => el("article", { className: "box", ariaLabel: e.name },
        el("div", { className: "row" },
          el("b", { className: "grow" }, e.name),
          el("span", { className: "quiet small mono" }, `${e.kind} · ${where(e)}`)),
        el("div", { className: "row small" },
          el("span", {}, `${t("storage.colKeys")}: ${keys(e)}`),
          e.approved ? chip("ok", t("storage.approved")) : chip("quiet", t("storage.notApproved"))),
        actions(e)))), el("p", { className: "quiet small" }, t("storage.explain")), said);
      said.textContent = sessionStorage.getItem("storage-said") ?? "";
      sessionStorage.removeItem("storage-said");
    }

    if (section === "agent") {
      const choices = [["none", "None"], ["hermes", "Hermes"], ["openclaw", "OpenClaw"]].map(([v, l]) => el("label", {}, el("input", { type: "radio", name: "assistant-pick", value: v, checked: S.assistant === v }), l));
      const pick = { get value() { return choices.map(c => c.firstChild).find(r => r.checked)?.value ?? "none"; } };
      const picker = el("div", { className: "radios", role: "radiogroup", ariaLabel: "Agent" }, ...choices);
      const key = el("input", { type: "password", autocomplete: "off", placeholder: "API key (saved in your OS keychain)", ariaLabel: "Assistant API key" });
      const gateway = gatewayCheck(key);
      const sync = () => gateway.select(pick.value);
      choices.forEach(c => (c.firstChild.onchange = sync));
      sync();
      const save = async () => {
        const which = pick.value;
        if (which !== "none" && key.value.trim()) await call("save_agent_key", { which, key: key.value });
        if (pick.value !== which) return;
        if (which !== "none") { await gateway.refresh(); gateway.ensureRunning(); }
        key.value = "";
        setAssistant(pick.value);
        out.textContent = "Saved.";
      };
      const sees = el("p", { id: "agent-sees" }, seesLine());
      body.append(rows(
        item("Provider", picker, gateway.field),
        item("What it sees", sees, privateNamesSwitch(() => (sees.textContent = seesLine()))),
        item("What it can do", "An agent with SwytchDrive tools (Hermes today) can check both accounts and preview copying all of A. Any agent can propose selections. You review and start every move.")),
        footer(save));
    }

    if (section === "policies") {
      const rules = await call("rules").catch(() => []);
      if (!rules.length) { body.append(notice("Cannot display the bundled policies.", "error", button("Check account", () => { section = "account"; rerender(); }))); return; }
      body.append(el("div", { className: "box" },
        el("div", { className: "boxhead" }, el("span", { className: "quiet small" }, `${rules.length} bundled policies, installed at setup. Workspace policies may differ.`), button("Open Policy Studio", () => go("studio"), { flat: true })),
        ...rules.map(r => el("div", { className: "rule" },
          el("div", {}, chip(EFFECT[r.effect] ?? "info", r.effect)),
          el("div", {}, el("p", {}, r.text || r.id), el("code", {}, `${r.id} · ${r.targets.join(", ")}`))))));
    }

    if (section === "approvals") {
      const info = await quiet("settings_info").catch(() => null);
      body.append(rows(
        item("In the app", "Held moves wait on Approvals. Approve covers one exact plan; a changed plan needs a new approval."),
        item("On your phone", el("div", { className: "row" }, el("span", {}, info?.telegram ? "Telegram is on" : "Off")),
          el("small", {}, "Turn on from a terminal: ", el("code", {}, "swytchdrive approvals telegram"))),
        item("Shortcuts", "No key approves or starts a move. Those always need a click on a reviewed dialog.")),
        el("div", { className: "setfoot" }, button("Open Approvals", () => go("approvals"))));
    }

    if (section === "data") {
      const info = await quiet("settings_info").catch(() => null);
      body.append(rows(
        item("Local records", el("code", {}, info?.data_dir ?? "Unavailable")),
        item("Encryption", "Scan, plan, chats and logs are encrypted with a data key kept in your OS keychain. Each file opens only in its own place."),
        item("Data key", el("div", { className: "row" }, el("code", { id: "data-key" }, (await quiet("data_key").catch(() => null)) ?? "Unavailable")),
          el("small", {}, "Rotate makes a new key and rewrites your records with it. Older audit lines keep opening with the old key, which stays in the keychain.")),
        item("Secrets", "API keys and Google sessions stay in the OS keychain. Nothing secret is kept in the window."),
        item("Where moves run", "In this app, on this device. Every Google call goes through Swytchcode.")));
      const said = el("p", { role: "status", className: "quiet small" });
      body.append(el("div", { className: "actions" }, button("Rotate data key", ev => busy(ev.currentTarget, async () => {
        try {
          const r = await call("rotate_data_key");
          $("#data-key").textContent = r.current;
          said.textContent = `New data key ${r.current}. ${r.rewritten} records rewritten.`;
        } catch (e) { said.textContent = String(e); }
      }))), said);
    }

    if (section === "device") {
      const d = S.doctor = await quiet("doctor").catch(() => S.doctor ?? {});
      body.append(rows(
        item(d?.demo ? "Container" : "Device", d?.runtime ?? "Unknown"),
        item("Swytchcode CLI", el("code", {}, d?.cli ?? "Not found")),
        item("Drive methods", `${d?.missing ?? "Unknown"} missing · setup ${d?.configured ? "ready" : "incomplete"}`),
        ...(d?.demo ? [item("Sign-in links", d.manual_login ? "Open each private link once in your browser." : d.relay ? "Opened through swytchdrive-demo." : "Open the private link on your desktop.")] : []),
        item("Motion", "Follows your system's reduced-motion setting."),
        item("Keyboard", el("div", { className: "shortcuts" }, ...SHORTCUTS.flatMap(([k, v]) => [el("kbd", {}, k), el("span", {}, v)])))));
      // F-109: what support needs, and nothing personal.
      const said = el("p", { role: "status", className: "quiet small" });
      body.append(el("div", { className: "actions" }, button("Export diagnostics", ev => busy(ev.currentTarget, async () => {
        try { const r = await call("export_diagnostics"); said.textContent = `Saved to ${r.path}. It holds versions, states and counts: no emails, file names or keys.`; }
        catch { said.textContent = "Couldn't write the file. Check the data folder."; }
      }))), said);
    }
  },
};
