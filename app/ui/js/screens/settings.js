// 9. Settings & rules. Rules are read-only here: Swytchcode enforces them, the app can't loosen them.
import { el, button, chip, call, quiet, busy, head, notice } from "../ui.js";
import { S, setAssistant } from "../state.js";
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
    main.append(head("Settings & rules", null, null, saveBtn), out);
    main.append(el("div", { className: "tabset", role: "group", ariaLabel: "Settings section" },
      ...[["connections", "Connections"], ["rules", "Rules"], ["assistant", "Assistant"], ["local", "Local data"]].map(([id, label]) => {
        const b = el("button", { type: "button", ariaPressed: String(tab === id) }, label);
        b.onclick = () => { tab = id; rerender(); };
        return b;
      })));

    if (tab === "connections") {
      const d = S.doctor = await quiet("doctor").catch(() => S.doctor);
      const key = el("input", { type: "password", autocomplete: "off", placeholder: "Paste a new Swytchcode API key", ariaLabel: "New Swytchcode API key" });
      main.append(el("div", { className: "box" }, el("dl", { style: "padding:0 20px" },
        el("div", {}, el("dt", {}, "Swytchcode CLI"), el("dd", { className: "row" }, d?.cli ? chip("ok", "Found") : chip("bad", "Not found"), el("code", { className: "quiet" }, d?.cli ?? ""))),
        el("div", {}, el("dt", {}, "API key"), el("dd", { className: "row" }, d?.token ? chip("ok", "Saved key") : chip("quiet", d?.session ? "Browser session" : "Optional"), el("div", { className: "inline grow" }, key,
          button("Replace key", async ev => busy(ev.currentTarget, async () => { await call("save_token", { token: key.value }); key.value = ""; await call("setup"); out.textContent = "Key replaced. Rules reloaded."; }))))),
        d?.token && el("div", {}, el("dt", {}, "Sign-in preference"), el("dd", {}, button("Forget saved key", async ev => busy(ev.currentTarget, async () => {
          if (S.running) { out.textContent = "Stop the active move first."; return; }
          await call("clear_token");
          S.doctor = await quiet("doctor");
          go("setup");
        })))),
        el("div", {}, el("dt", {}, "Local execution"), el("dd", {}, "Moves run in this app on this device. No TTox.Tech server.")),
        el("div", {}, el("dt", {}, "Online policy checks"), el("dd", {}, "Every Google call goes through Swytchcode, which needs the network.")))));
    }

    if (tab === "rules") {
      const rules = await call("rules").catch(() => []);
      if (!rules.length) { main.append(notice("Cannot display the bundled rules.", "error", button("Check connection", () => { tab = "connections"; rerender(); }))); return; }
      main.append(el("div", { className: "box" },
        el("div", { className: "boxhead" }, el("h2", { className: "row" }, el("span", { className: "label" }, "Bundled rules"), `${rules.length} rules`), el("span", { className: "sub" }, "Installed into SwytchDrive's Swytchcode project at setup")),
        ...rules.map(r => el("div", { className: "rule" },
          el("div", {}, chip(EFFECT[r.effect] ?? "info", r.effect)),
          el("div", {}, el("p", {}, r.text || r.id), el("code", {}, `${r.id} · ${r.targets.join(", ")}`))))));
      main.append(notice("This preview shows the bundled template. Workspace rules may differ. Check Swytchcode before migrating.", ""));
    }

    if (tab === "assistant") {
      const pick = el("select", { ariaLabel: "Assistant" }, ...[["none", "None"], ["hermes", "Hermes"], ["openclaw", "OpenClaw"]].map(([v, l]) => el("option", { value: v, selected: S.assistant === v }, l)));
      const key = el("input", { type: "password", autocomplete: "off", placeholder: "API key (saved in your OS keychain)", ariaLabel: "Assistant API key" });
      main.append(el("div", { className: "box" }, el("dl", { style: "padding:0 20px" },
        el("div", {}, el("dt", {}, "Assistant"), el("dd", {}, pick)),
        el("div", {}, el("dt", {}, "API key"), el("dd", {}, key)),
        el("div", {}, el("dt", {}, "What it sees"), el("dd", {}, "File names and sizes from the scan, and the job's counts and error notes. Never keys, tokens or file contents.")),
        el("div", {}, el("dt", {}, "What it can do"), el("dd", {}, "Propose a selection or explain what happened. It can't start, approve or change a move.")))));
      save = async () => {
        if (pick.value !== "none" && key.value.trim()) await call("save_agent_key", { which: pick.value, key: key.value });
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
