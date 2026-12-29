// First run, one question per step: sign in to Swytchcode, then choose how you want to work.
// Workspace, device details and the agent's own controls live in Settings. Google accounts and
// storage are connected inside the app, by chat or on Connect.
import { el, button, quiet, busy, dialog, toggle } from "../ui.js";
import { S, setAssistant, setMode } from "../state.js";
import { AGENTS, connectAgent, autoStartHermes, chatOn, hideNames, seesLine } from "../gateway.js";
import { go } from "../app.js";
import { workspaceField } from "../workspace.js";
import { problem, reason, showProblem, withCode } from "../problem.js";
import { t } from "../strings.js";

const signedIn = d => !!(d?.session || d?.token || d?.environment);
// These come from the app in plain words. Anything else could carry details, so it is not shown.
const SAFE = /^(Workspace selection failed|Check the API key format|Project setup failed|Check the project workspace|Tenant status failed|Unlock credential storage|Device busy)\./;
export const setupProblem = e => SAFE.test(String(e)) || String(e) === t("setup.incomplete") ? String(e) : withCode(t("setup.prepFailed"), e);

export default {
  // `browser`: from Settings, sign in with the browser in place of the saved key.
  async render(main, { browser = false } = {}) {
    let visit = 0;  // a sign-in still waiting stops when the person moves to another step
    const show = (title, text, ...body) => {
      visit++;
      const page = el("div", { className: "setup" }, el("img", { className: "lockup", src: "img/lockup.svg", alt: "SwytchDrive" }),
        el("h1", { id: "screen-title" }, t(title)), text ? el("p", { className: "quiet" }, text) : null, ...body);
      main.replaceChildren(page);
      document.title = `${t(title)} · SwytchDrive`;
      return page;
    };
    const foot = (...kids) => el("p", { className: "quiet small foot" }, ...kids);
    const link = (key, onclick) => el("button", { type: "button", className: "link", onclick }, t(key));
    const refresh = async () => { S.doctor = await quiet("doctor").catch(() => S.doctor ?? {}); };

    const first = () => !S.doctor?.cli ? noCli() : S.doctor.locked ? locked() : S.doctor.session && S.doctor.token ? choose() : signedIn(S.doctor) ? prepare(null) : signIn();

    const noCli = () => show("setup.cliTitle", t("setup.cliText"), el("code", {}, "npm i -g swytchcode"),
      button(t("setup.cliAgain"), ev => busy(ev.currentTarget, async () => { await refresh(); first(); }), { primary: true }));

    const locked = () => {
      const out = el("p", { role: "status", className: "small bad" });
      show("setup.lockTitle", t("setup.lockText"),
        button(t("setup.lockAgain"), ev => busy(ev.currentTarget, async () => {
          await refresh();
          // Everything saved can be read again, so the app opens as it does on any start.
          if (S.doctor.locked) out.textContent = t("setup.lockStill"); else location.reload();
        }), { primary: true }), out, foot(t("setup.lockNote")),
        el("details", { className: "small quiet" }, el("summary", {}, t("setup.lockNone")), el("p", {}, t("setup.lockNoneText"))));
    };

    const signIn = () => show("setup.signTitle", t("setup.signText"),
      button(t("setup.browser"), ev => busy(ev.currentTarget, waitForBrowser), { primary: true }),
      button(t("setup.useKey"), apiKey), foot(t("setup.step1")));

    // Two sign-ins can be two Swytchcode accounts, so the person says which one counts.
    const choose = () => {
      const out = el("p", { role: "status", className: "small bad" });
      const use = (keep, label, primary) => button(t(label), ev => busy(ev.currentTarget, async () => {
        try { await quiet("keep_sign_in", { keep }); location.reload(); } catch (e) { out.textContent = withCode(t(reason(e).includes("is busy") ? "signin.busy" : "setup.whichFailed"), e); }
      }), { primary });
      show("setup.whichTitle", t("setup.whichText"),
        el("dl", {}, el("div", {}, el("dt", {}, t("setup.whichBrowser")), el("dd", {}, S.doctor.session)),
          el("div", {}, el("dt", {}, t("setup.key")), el("dd", {}, t("setup.whichKeyOwner")))),
        use("browser", "setup.useBrowser", true), use("key", "setup.keepKey"), out, foot(t("setup.whichNote")));
    };

    // Signed in with the browser. Asked for from Settings, that sign-in replaces the key.
    const signedInNow = async () => {
      if (browser && S.doctor?.token && S.doctor.session) {
        try { await quiet("keep_sign_in", { keep: "browser" }); return location.reload(); } catch { /* both are still there: ask */ }
      }
      first();
    };

    const waitForBrowser = async () => {
      let pending;
      const mine = visit;
      try { pending = await quiet("swytchcode_login"); } catch { return failed(); }
      if (mine !== visit) return;
      if (!pending) { await refresh(); return signedInNow(); }
      const url = pending.manual;
      const copied = el("span", { role: "status" });
      // A link comes back only when no browser could be reached: then it is the way in, not a footnote.
      const field = url ? el("input", { value: url, readOnly: true, spellcheck: false, ariaLabel: t("setup.link"), onfocus: ev => ev.target.select() }) : null;
      const copy = async () => {
        field.focus();
        try { await navigator.clipboard.writeText(url); copied.textContent = t("setup.linkCopied"); }
        catch { copied.textContent = t("setup.linkByHand"); }
      };
      show("setup.waitTitle", t(url ? "setup.waitLink" : "setup.waitText"),
        el("p", { className: "state pending" }, el("span", { className: "dot", ariaHidden: "true" }), t("setup.waiting")),
        field, url ? button(t("setup.copyLink"), copy, { primary: true }) : button(t("setup.openAgain"), ev => busy(ev.currentTarget, waitForBrowser)),
        button(t("setup.cancel"), browser ? () => go("settings") : signIn, { flat: true }), copied);
      const now = visit, until = Date.now() + 10 * 60 * 1000;
      const poll = async () => {
        if (now !== visit || !main.isConnected) return;
        if (Date.now() > until) return failed();
        if (await quiet("swytchcode_session").catch(() => null)) {
          await refresh();
          if (now === visit) signedInNow();
          return;
        }
        setTimeout(poll, 3000);
      };
      setTimeout(poll, 3000);
    };
    const failed = () => show("setup.failTitle", t("setup.failText"),
      button(t("setup.again"), ev => busy(ev.currentTarget, waitForBrowser), { primary: true }), button(t("setup.useKey"), apiKey));

    const apiKey = (why = "") => {
      const key = el("input", { id: "sc-key", type: "password", autocomplete: "off", spellcheck: false });
      const out = el("p", { role: "status", className: "small bad" }, typeof why === "string" && why ? problem(why) : "");
      const next = button(t("setup.continue"), ev => busy(ev.currentTarget, async () => {
        const token = key.value.trim();
        if (!token) { out.textContent = t("setup.keyEmpty"); key.setAttribute("aria-invalid", "true"); key.focus(); return; }
        key.value = "";
        await prepare(token);
      }), { primary: true });
      key.onkeydown = ev => { if (ev.key === "Enter") next.click(); };
      show("setup.keyTitle", t("setup.keyText"),
        el("label", { className: "field" }, el("span", {}, t("setup.key")), key, el("small", {}, t("setup.keySaved"))), out,
        next, button(t("setup.back"), signIn, { flat: true }));
      key.focus();
    };

    // Installs the methods and the policy once. A pasted key stays in this closure only.
    const prepare = async (token, pick = null) => {
      const ready = S.doctor?.configured && !token && !pick;
      show("setup.prepTitle", t("setup.prepText"), el("p", { className: "state pending", role: "status" }, el("span", { className: "dot", ariaHidden: "true" }), t("setup.prepWait")));
      try {
        // Set up already: only see that the workspace is one of the account now signed in.
        const names = ready ? await quiet("check_workspace") : await quiet("setup", { token, workspaceName: pick?.name ?? null, create: !!pick?.create });
        if (names) return workspace(token, names);
        if (ready) return mode();
        await refresh();
        if (!S.doctor.configured || !signedIn(S.doctor)) throw t("setup.incomplete");
        mode();
      } catch (e) {
        const why = String(e);
        if (ready && !/not signed in|refused/i.test(reason(why))) return mode();
        if (why.startsWith("Policy pack differs.")) return rules(token);
        const text = setupProblem(why);
        if (token) return apiKey(text);
        show("setup.prepFailTitle", problem(text), button(t("setup.again"), () => prepare(null), { primary: true }), button(t("setup.otherAccount"), signOut, { flat: true }));
      }
    };
    const workspace = (token, names) => {
      const pick = workspaceField(names), out = el("p", { role: "status", className: "small bad" });
      show("workspace.title", t("workspace.text"), pick.view,
        button(t("setup.continue"), ev => busy(ev.currentTarget, async () => {
          try { await prepare(token, pick.value()); } catch (e) { showProblem(out, e); }
        }), { primary: true }), out, foot(t("workspace.later")));
    };
    // The installed policy is from another version, or was edited. It is never replaced silently.
    const rules = token => {
      const out = el("p", { role: "status", className: "small" });
      show("setup.rulesTitle", t("setup.rulesText"),
        button(t("setup.rulesUse"), ev => busy(ev.currentTarget, async () => {
          try { await quiet("replace_policy_pack"); } catch (e) { showProblem(out, e); return; }
          await prepare(token);
        }), { primary: true }), out, foot(t("setup.rulesNote")));
    };

    const signOut = () => {
      const out = el("p", { role: "status", className: "small bad" });
      const d = dialog({ title: t("setup.outTitle"), body: [el("p", {}, t("setup.outText", { who: S.doctor?.session ?? t("setup.thisAccount") })), out],
        actions: [button(t("setup.cancel"), () => d.close()), button(t("setup.out"), ev => busy(ev.currentTarget, async () => {
          try {
            if (S.doctor?.session) await quiet("swytchcode_logout");
            if (S.doctor?.token) await quiet("clear_token");
            await refresh();
            d.close();
            signedIn(S.doctor) ? first() : signIn();
          } catch (e) { showProblem(out, e); }
        }), { primary: true })] });
    };

    const mode = async () => {
      const which = el("select", { ariaLabel: t("setup.agent") });
      for (const [id, name] of Object.entries(AGENTS)) which.append(el("option", { value: id, selected: S.assistant === id }, name));
      const radio = (value, title, text, ...more) => el("div", { className: "option" },
        el("label", {}, el("input", { type: "radio", name: "work", value, checked: (value === "agentic") === (S.view !== "manual") }),
          el("span", {}, el("strong", {}, t(title)), el("small", {}, t(text)))), ...more);
      const sees = el("p", { className: "small quiet", id: "agent-sees" }, seesLine());
      const agentic = radio("agentic", "setup.withAgent", "setup.withAgentText",
        el("div", { className: "more" }, el("label", { className: "row" }, el("span", { className: "quiet small" }, t("setup.agent")), which),
          el("details", {}, el("summary", {}, t("setup.sees")), sees, el("label", { className: "row" }, toggle(t("agent.hide"), S.privateNames, async on => { await hideNames(on); sees.textContent = seesLine(); }), el("span", { className: "small" }, t("agent.hide"))))));
      const page = show("setup.modeTitle", t("setup.modeText"), el("div", { className: "options", role: "radiogroup", ariaLabel: t("setup.modeTitle") }, agentic, radio("manual", "setup.manual", "setup.manualText")),
        button(t("setup.open"), ev => busy(ev.currentTarget, async () => {
          const manual = page.querySelector("[name=work]:checked").value === "manual";
          setMode(manual ? "manual" : "agentic");
          if (manual || await ready(which.value)) return finish(which.value);
          connect(which.value);
        }), { primary: true }),
        foot(t("setup.step2"), " ", S.doctor?.session ? t("setup.signedInAs", { who: S.doctor.session }) : t("setup.signedInKey"), " ", link("setup.notYou", signOut)));
      // Say which agent is already on this computer.
      for (const o of which.options) quiet("assistant_cli", { which: o.value }).then(([found]) => {
        o.textContent = t(found ? "setup.found" : "setup.notFound", { name: AGENTS[o.value] });
      }).catch(() => {});
    };
    const ready = async which => {
      if (which !== "hermes") return quiet("agent_key_status", { which }).catch(() => false);
      const h = await quiet("hermes_status").catch(() => null);
      return !!h?.installed && !!(h.gemini || h.signed_in);
    };
    const connect = which => {
      const agent = connectAgent(which), out = el("p", { role: "status", className: "small bad" });
      show(which === "hermes" ? "setup.hermesTitle" : "setup.openclawTitle", t(which === "hermes" ? "setup.hermesText" : "setup.openclawText"), agent.view, out,
        button(t("setup.open"), ev => busy(ev.currentTarget, async () => {
          try { await agent.save(); } catch (e) { showProblem(out, e); return; }
          finish(which);
        }), { primary: true }), button(t("setup.back"), mode, { flat: true }), foot(t("setup.later")));
    };
    const finish = which => {
      setAssistant(which);
      autoStartHermes();
      go(chatOn() ? "console" : "connect");
    };

    await (browser ? waitForBrowser() : first());
  },
};
