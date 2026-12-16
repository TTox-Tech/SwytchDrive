// 10. Assistant drawer. It proposes, the person applies. Replies are plain text (textContent).
import { $, icon, el, button, quiet, n, dialog, busy } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { agenticMode } from "../gateway.js";

const NAMES = { hermes: "Hermes", openclaw: "OpenClaw" };

// A model reply alone never starts a full scan. Large Drives take long and load the API quota.
const confirmFullScan = () => new Promise(resolve => {
  const d = dialog({ title: "Scan all of A?", body: [
    el("p", {}, "Hermes asked for a read-only preview of everything in account A. This lists every file and can take a long time on a large Drive. Nothing is copied and no plan is saved.")
  ], actions: [button("Cancel", () => d.close()), button("Scan all of A", () => { d.returnValue = "scan"; d.close(); }, { primary: true })] });
  d.returnValue = "";
  d.addEventListener("close", () => resolve(d.returnValue === "scan"), { once: true });
});
let collapsed = localStorage.getItem("assistant-panel") === "closed";

export function openAssistant() {
  collapsed = !collapsed;
  localStorage.setItem("assistant-panel", collapsed ? "closed" : "open");
  syncAssistant(false);
  (collapsed ? $("#open-assistant") : $("#drawer textarea, #drawer .thread button"))?.focus();
}

export function syncAssistant(gate) {
  const d = $("#drawer");
  const toggle = $("#open-assistant");
  toggle.replaceChildren(icon("cube"), NAMES[S.assistant] || "Hermes", el("kbd", {}, "Alt J"));
  d.hidden = gate || collapsed;
  toggle.setAttribute("aria-expanded", String(!d.hidden));
  const key = S.assistant + (agenticMode() ? ":agentic" : "");
  if (d.dataset.agent === key) return;
  d.dataset.agent = key;
  const history = [];
  let review = null;
  let proposal = null, proposalScan = null, original = [];
  let request = null, limited = false;
  const name = NAMES[S.assistant];
  const agentic = S.assistant === "hermes" && agenticMode();
  const thread = el("div", { className: "thread", role: "log", ariaLive: "polite" });
  const paint = () => {
    thread.replaceChildren();
    if (!name) {
      thread.append(el("p", {}, "Ask about a move or propose a file selection."), button("Set up Hermes", () => go("settings", { tab: "assistant" })));
      return;
    }
    if (!history.length && !proposal) thread.append(
      el("p", { className: "quiet" }, "Chat shares messages, check results and job counts. Proposals share names and sizes for checked items, or the full scan if none are checked (up to 200)."),
      ...[...(agentic ? [["Plan a move", "Check both accounts, scan A and draft a copy plan for one folder I name. Then ask me to approve."]] : []),
        ...(name === "Hermes" ? [["Check both accounts", "Check my Drive accounts and available space."],
        ["Preview all copies", "Preview copying everything from Drive A to B."]] : []),
        ["Explain my plan", "Explain my job counts and any pending decisions."],
        ["Review risks", "What should I check before approving a copy or transfer?"],
        ["Troubleshoot", "Explain likely causes of the failed count. Separate assumptions from facts."]].map(([label, prompt]) =>
        button(label, () => { ask.value = prompt; ask.focus(); }, { flat: true })),
      button("Draft a rule", () => go("studio", { tab: "Assistant" })));
    for (const [who, text] of (review ? history.slice(0, -1) : history)) thread.append(el("p", { className: `msg ${who === "user" ? "you" : ""}` }, who === "user" ? `You: ${text}` : text));
    if (review) {
      thread.append(el("div", { className: "inset" },
        el("span", { className: "label" }, "SwytchDrive · Read-only result"),
        el("p", {}, review.details),
        el("small", {}, "No Drive changes. No approval granted."),
        el("div", { className: "actions" },
          button("Review inventory", () => go("inventory", { rescan: !S.scan }), { disabled: S.running }),
          button("Security Center", () => go("security")))));
    }
    if (limited) {
      thread.append(el("div", { className: "inset" },
        el("span", { className: "label" }, "Model usage limit"),
        el("p", {}, "Your model provider refused more requests for now (HTTP 429). Your plan and files are unchanged."),
        el("p", {}, "Wait for the limit to reset, or add a second model in a terminal: ", el("code", {}, "hermes fallback add"),
          " (or switch with ", el("code", {}, "hermes model"), "). Then stop and start Hermes in Settings."),
        el("div", { className: "actions" }, button("Assistant settings", () => go("settings", { tab: "assistant" })))));
    }
    if (request) {
      thread.append(el("div", { className: "inset", ariaLabel: "Move request" },
        el("span", { className: "label" }, `${name} asks to move · plan ${request.fingerprint}`),
        el("p", {}, request.summary),
        el("small", {}, "Nothing moves until you approve. Approve covers only this exact plan; Telegram also asks if it is on."),
        el("div", { className: "actions" },
          button("Deny", ev => decide(ev.currentTarget, false)),
          button("Review plan", () => go("plan")),
          button("Approve and start", ev => decide(ev.currentTarget, true), { primary: true, disabled: S.running }))));
    }
    if (proposal) {
      thread.append(el("div", { className: "inset" },
        el("span", { className: "label" }, "Proposed selection"),
        el("p", {}, `${n(proposal.length)} items from the scan match. Applying replaces your checked items. Review folder contents and overrides before starting.`),
        el("div", { className: "actions" },
          button("Dismiss", () => { proposal = null; paint(); }),
          button("Apply to plan", () => { if (S.running || proposalScan !== S.scan || original.length !== S.picked.size || original.some(id => !S.picked.has(id))) {
            proposal = null;
            status.textContent = "The scan changed, selection changed or a move started. Request a new selection.";
            paint();
            return;
          }
          S.picked = new Set(proposal); S.plan = null; proposal = null; go("plan"); }, { primary: true, disabled: S.running }))));
    }
    thread.scrollTop = thread.scrollHeight;
  };

  const decide = (btn, approve) => busy(btn, async () => {
    try {
      const plan = await quiet("agent_request_decide", { approve });
      request = null;
      history.push(["assistant", approve ? "Approved. Starting the move." : "Request denied. Nothing moved."]);
      paint();
      if (plan) { S.job = null; go("move", { start: true, plan }); }
    } catch (e) {
      request = null;
      status.textContent = String(e).includes("plan changed") ? "The plan changed after the request. Review it on Plan; nothing moved." : "Could not record your answer. Nothing moved.";
      paint();
    }
  });
  const checkRequest = async () => {
    if (!agentic || !thread.isConnected) return;
    const next = await quiet("agent_request").catch(() => null);
    if (JSON.stringify(next) !== JSON.stringify(request)) { request = next; paint(); }
  };
  if (agentic) {
    const timer = setInterval(() => thread.isConnected ? (!d.hidden && checkRequest()) : clearInterval(timer), 5000);
    checkRequest();
  }
  const ask = el("textarea", { maxLength: 4000, placeholder: name ? "Message, e.g. move only my Photos folder first" : "No assistant selected", disabled: !name, ariaLabel: "Message the assistant" });
  const status = el("p", { role: "status", className: "small quiet" });
  const send = async kind => {
    const text = ask.value.trim();
    if (!text || !name || ask.disabled) return;
    review = null;
    proposal = null;
    limited = false;
    ask.disabled = true;
    ask.value = "";
    history.push(["user", text]);
    paint();
    status.textContent = kind === "pick" ? "Preparing a proposal…" : "Waiting for the assistant…";
    try {
      if (kind === "pick") {
        if (!S.scan) throw new Error("Scan account A first, so there is something to pick from.");
        if (S.running) throw new Error("This run is locked. Start a new plan to change the order.");
        const scope = [...S.picked];
        if (scope.length > 200 || (!scope.length && S.scan.files > 200)) {
          status.textContent = "Check 1–200 items in Inventory first.";
          history.pop(); ask.disabled = false; ask.value = text; paint(); return;
        }
        original = scope;
        proposalScan = S.scan;
        proposal = await quiet("agent_pick", { which: S.assistant, ask: text, scope });
        history.push(["assistant", proposal.length ? `Proposal ready: ${n(proposal.length)} items.` : "I couldn't match that to anything in the scan."]);
        if (!proposal.length) proposal = null;
      } else {
        const which = S.assistant;
        const reply = (await quiet("agent_chat", { which, history, agentic })).trim();
        if (!thread.isConnected || which !== S.assistant) return;
        if (which === "hermes" && ["CHECK_DRIVE", "PREVIEW_COPY_ALL"].includes(reply)) {
          const preview = reply === "PREVIEW_COPY_ALL";
          if (preview && !(await confirmFullScan())) {
            history.push(["assistant", "Full preview cancelled. No scan ran."]);
            status.textContent = "";
            ask.disabled = false;
            paint();
            return;
          }
          status.textContent = preview ? "Scanning all of A for a copy preview…" : "Checking accounts and local rules…";
          try {
            const result = await quiet(preview ? "assistant_copy_preview" : "drive_preflight");
            const p = result.copy_preview;
            const size = bytes => bytes == null ? "unknown" : n(bytes) + " bytes";
            const details = preview
              ? `All of A · ${n(p.eligible)} eligible files · ${n(p.skipped)} skipped · ${size(p.bytes)}. Capacity ${p.fits == null ? "unknown" : p.fits ? "sufficient" : "insufficient"}. This independent preview ignores manual selections. No plan saved.`
              : `A and B are distinct. Free on B · ${size(result.destination_free)}. Local policy checks passed.`;
            review = { details };
            history.push(["assistant", details + " No Drive changes. No approval granted."]);
          } catch {
            history.push(["assistant", "Read-only check incomplete. Check Accounts, Security Center and active tasks. No migration started."]);
          }
        } else history.push(["assistant", reply]);
        await checkRequest();
      }
      status.textContent = "";
    } catch (e) {
      history.pop();
      ask.value = text;
      limited = String(e).includes("usage limit");
      status.textContent = limited ? "" : !S.scan && kind === "pick" ? "Scan account A first." : "Request failed. Check the local gateway, model and API key. Your plan is unchanged.";
    }
    history.splice(0, Math.max(0, history.length - 20));
    ask.disabled = false;
    paint();
  };
  ask.onkeydown = ev => { if (ev.key === "Enter" && !ev.shiftKey) { ev.preventDefault(); send("chat"); } };

  d.replaceChildren(
    el("div", { className: "dialoghead" },
      el("div", {}, el("h2", { id: "drawer-title", className: "row" }, icon("cube", 22), name || "Hermes"), el("span", { className: "sub" }, agentic ? "Agentic · you approve every move" : name === "Hermes" ? "Read-only checks & previews" : name ? "Proposal only" : "Not configured")),
      button("Collapse", openAssistant, { flat: true, ico: "right" })),
    thread);
  if (name) d.append(el("div", { className: "composer" }, ask, status,
      el("div", { className: "actions" }, button("Propose selection", () => send("pick"), { disabled: !name }), button("Send", () => send("chat"), { disabled: !name }),
        button("Clear chat", () => {
          if (ask.disabled) return;
          history.length = 0; proposal = review = null; limited = false; ask.value = ""; status.textContent = ""; paint();
        }, { flat: true }))));
  paint();
}
