// 10. Assistant drawer. It proposes, the person applies. Replies are plain text (textContent).
import { $, icon, el, button, quiet, n, dialog, busy } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { agenticMode, chatOn } from "../gateway.js";
import { askForm } from "../askform.js";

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

// One conversation per assistant and mode, shared by the drawer and the Console screen.
// Each mounted view registers a painter; any change repaints every view that is still attached.
const C = { key: null, turn: 0 };
const painters = new Set();
const paintAll = () => { for (const p of [...painters]) p(); };
// While a reply is pending, every status line shows how long it has been waiting.
const statuses = new Set();
const waited = () => C.busy && C.since ? ` ${Math.round((Date.now() - C.since) / 1000)} s` : "";
const tick = () => { for (const s of [...statuses]) s.isConnected ? (s.firstChild ? s.firstChild.textContent = C.status + waited() : null) : statuses.delete(s); };
setInterval(() => { if (C.busy) tick(); }, 1000);
function useChat(key) {
  if (C.key === key) return;
  Object.assign(C, { key, history: [], ask: null, review: null, proposal: null, proposalScan: null, original: [], request: null, limited: false, status: "", busy: false });
}
export const chatKey = () => S.assistant + (agenticMode() ? ":agentic" : "");

export function syncAssistant(gate, onConsole = false) {
  const d = $("#drawer");
  const toggle = $("#open-assistant");
  toggle.replaceChildren(icon("cube"), NAMES[S.assistant] || "Hermes", el("kbd", {}, "Alt J"));
  // Manual (or no assistant): no chat anywhere, not even the button.
  toggle.hidden = gate || !chatOn();
  d.hidden = gate || onConsole || collapsed || !chatOn();
  toggle.setAttribute("aria-expanded", String(!d.hidden));
  // On Console the chat fills the page, so the drawer holds no second copy.
  if (onConsole || !chatOn()) { d.replaceChildren(); delete d.dataset.agent; return; }
  const key = chatKey();
  if (d.dataset.agent === key) return;
  d.dataset.agent = key;
  const name = NAMES[S.assistant];
  const agentic = S.assistant === "hermes" && agenticMode();
  d.replaceChildren(
    el("div", { className: "dialoghead" },
      el("div", {}, el("h2", { id: "drawer-title", className: "row" }, icon("cube", 22), name || "Hermes"), el("span", { className: "sub" }, agentic ? "Agentic · you approve every move" : name === "Hermes" ? "Read-only checks & previews" : name ? "Proposal only" : "Not configured")),
      button("Collapse", openAssistant, { flat: true, ico: "right" })));
  mountChat(d);
}

/** Thread and composer for the current assistant, appended to host. */
export function mountChat(host, { roomy = false } = {}) {
  useChat(chatKey());
  const name = NAMES[S.assistant];
  const agentic = S.assistant === "hermes" && agenticMode();
  const thread = el("div", { className: "thread" + (roomy ? " roomy" : ""), role: "log", ariaLive: "polite" });
  const ask = el("textarea", { maxLength: 4000, placeholder: name ? (agentic ? "Ask Hermes, or tell it what to move…" : "Message, e.g. move only my Photos folder first") : "No assistant selected", disabled: !name, ariaLabel: "Message the assistant" });
  const status = el("p", { role: "status", className: "small quiet row" }, el("span", {}),
    button("Stop waiting", () => {
      // The model may still finish its step; its late reply is dropped, and the box is free again.
      C.turn++; C.busy = false; C.since = 0;
      C.history.push(["assistant", "Stopped waiting. Nothing new was approved; check Move and Approvals for anything already requested."]);
      C.status = ""; paintAll(); ask.focus();
    }, { flat: true }));
  statuses.add(status);
  // ask_person: a short form docked right above the message box. Answering sends a message.
  const askSlot = el("div", {});
  let askShown = null;
  const paintAsk = () => {
    if (askShown === C.ask) return;
    askShown = C.ask;
    askSlot.replaceChildren(...(C.ask ? [askForm(C.ask, { name,
      onAnswer: async text => { await quiet("agent_ask_clear").catch(() => {}); C.ask = null; paintAll(); ask.value = text; send("chat"); },
      onDismiss: async () => { await quiet("agent_ask_clear").catch(() => {}); C.ask = null; paintAll(); ask.focus(); } })] : []));
  };
  const who = el("span", { className: "who" }, el("span", { className: "avatar", ariaHidden: "true" }, (name || "H")[0]), name || "Hermes");
  const say = text => el("div", { className: "msg" }, who.cloneNode(true), el("p", {}, text));
  const card = (cls, label, ...kids) => el("div", { className: `inset ${cls}` }, el("span", { className: "label" }, label), ...kids);
  const paint = () => {
    thread.replaceChildren();
    paintAsk();
    status.firstChild.textContent = C.status + waited();
    status.lastChild.hidden = !C.busy;
    ask.disabled = !name || C.busy;
    if (!name) {
      thread.append(el("p", {}, "Ask about a move or propose a file selection."), button("Set up Hermes", () => go("settings", { tab: "assistant" })));
      return;
    }
    if (!C.history.length && !C.proposal) thread.append(
      el("p", { className: "quiet" }, "Chat shares messages, check results and job counts. Proposals share names and sizes for checked items, or the full scan if none are checked (up to 200)."),
      el("div", { className: "starters" }, ...[...(agentic ? [["Plan a move", "Check both accounts, scan A and draft a copy plan for one folder I name. Then ask me to approve."]] : []),
        ...(name === "Hermes" ? [["Check both accounts", "Check my Drive accounts and available space."],
        ["Preview all copies", "Preview copying everything from Drive A to B."]] : []),
        ["Explain my plan", "Explain my job counts and any pending decisions."],
        ["Review risks", "What should I check before approving a copy or transfer?"],
        ["Troubleshoot", "Explain likely causes of the failed count. Separate assumptions from facts."]].map(([label, prompt]) =>
        button(label, () => { ask.value = prompt; ask.focus(); }, { flat: true })),
      button("Draft a policy", () => go("studio", { tab: "Assistant" }), { flat: true })));
    for (const [w, text] of (C.review ? C.history.slice(0, -1) : C.history)) thread.append(w === "user" ? el("p", { className: "msg you" }, text) : say(text));
    if (C.review) {
      thread.append(card("", "SwytchDrive · Read-only result",
        el("p", {}, C.review.details),
        el("small", {}, "No Drive changes. No approval granted."),
        el("div", { className: "actions" },
          button("Review inventory", () => go("inventory", { rescan: !S.scan }), { disabled: S.running }),
          button("Security Center", () => go("security")))));
    }
    if (C.limited) {
      thread.append(card("", "Model usage limit",
        el("p", {}, "Your model provider refused more requests for now (HTTP 429). Your plan and files are unchanged."),
        el("p", {}, "Wait for the limit to reset, or add a second model in a terminal: ", el("code", {}, "hermes fallback add"),
          " (or switch with ", el("code", {}, "hermes model"), "). Then stop and start Hermes in Settings."),
        el("div", { className: "actions" }, button("Assistant settings", () => go("settings", { tab: "assistant" })))));
    }
    if (C.offline) {
      const start = button(`Start ${name}`, ev => busy(ev.currentTarget, async () => {
        C.status = `Starting ${name}…`; paintAll();
        try {
          await quiet("start_hermes", { agentic });
          for (let i = 0; i < 45; i++) {
            if (await quiet("agent_port_open", { which: S.assistant }).catch(() => false)) { C.offline = false; C.status = `${name} is running. Send your message again.`; paintAll(); return; }
            await new Promise(resolve => setTimeout(resolve, 1000));
          }
          C.status = `${name} did not start. Check Settings → Assistant.`;
        } catch { C.status = `Could not start ${name}. Check Settings → Assistant.`; }
        paintAll();
      }), { primary: true, disabled: S.assistant !== "hermes" });
      thread.append(card("", `${name} isn't running`,
        el("p", {}, "Nothing answers on its local port, so your message was not sent. It is back in the box."),
        el("div", { className: "actions" }, start, button("Assistant settings", () => go("settings", { tab: "assistant" }), { flat: true }))));
    }
    // The request names the accounts of its plan. With either one signed out it can't run.
    if (C.request && S.accounts.source && S.accounts.dest) {
      const box = card("ask", `${name} asks to move · plan ${C.request.fingerprint}`,
        el("p", { className: "lead" }, C.request.summary),
        el("small", {}, "Nothing moves until you approve. Approve covers only this exact plan; Telegram also asks if it is on. The policy pack still checks every call."),
        el("div", { className: "actions" },
          button("Approve and start", ev => decide(ev.currentTarget, true), { primary: true, disabled: S.running }),
          button("Deny", ev => decide(ev.currentTarget, false)),
          button("Review plan", () => go("plan"), { flat: true })));
      box.setAttribute("aria-label", "Move request");
      thread.append(box);
    }
    if (C.policy) {
      const box = card("ask", `${name} proposes policies · ${C.policy.name}`,
        el("ul", {}, ...C.policy.lines.map(line => el("li", {}, line))),
        el("small", {}, "These only add restrictions to future plans. Nothing is active until you activate it. The Swytchcode policy pack still checks every call."),
        el("div", { className: "actions" },
          button("Activate policies", ev => decidePolicy(ev.currentTarget, true), { primary: true, disabled: S.running }),
          button("Deny", ev => decidePolicy(ev.currentTarget, false)),
          button("Open Policy Studio", () => go("studio", { tab: "Policies" }), { flat: true })));
      box.setAttribute("aria-label", "Policy proposal");
      thread.append(box);
    }
    if (C.proposal) {
      thread.append(card("", "Proposed selection",
        el("p", {}, `${n(C.proposal.length)} items from the scan match. Applying replaces your checked items. Review folder contents and overrides before starting.`),
        el("div", { className: "actions" },
          button("Dismiss", () => { C.proposal = null; paintAll(); }),
          button("Apply to plan", () => { if (S.running || C.proposalScan !== S.scan || C.original.length !== S.picked.size || C.original.some(id => !S.picked.has(id))) {
            C.proposal = null;
            C.status = "The scan changed, selection changed or a move started. Request a new selection.";
            paintAll();
            return;
          }
          S.picked = new Set(C.proposal); S.plan = null; C.proposal = null; go("plan"); }, { primary: true, disabled: S.running }))));
    }
    thread.scrollTop = thread.scrollHeight;
  };

  const decide = (btn, approve) => busy(btn, async () => {
    try {
      const plan = await quiet("agent_request_decide", { approve });
      C.request = null;
      C.history.push(["assistant", approve ? "Approved. Starting the move." : "Request denied. Nothing moved."]);
      paintAll();
      if (plan) { S.job = null; go("move", { start: true, plan }); }
    } catch (e) {
      C.request = null;
      C.status = String(e).includes("plan changed") ? "The plan changed after the request. Review it on Plan; nothing moved." : "Could not record your answer. Nothing moved.";
      paintAll();
    }
  });
  const decidePolicy = (btn, activate) => busy(btn, async () => {
    try {
      const count = await quiet("policy_request_decide", { activate });
      C.history.push(["assistant", activate ? `Activated ${count} ${count === 1 ? "policy" : "policies"}. They apply to the next plan.` : "Policy proposal denied. Nothing changed."]);
    } catch (e) {
      C.status = String(e).includes("changed") ? "Your local rules changed after the proposal. Ask for a new one; nothing changed." : "Could not record your answer. Nothing changed.";
    }
    C.policy = null;
    paintAll();
  });
  const checkRequest = async () => {
    if (!agentic || !thread.isConnected) return;
    const next = await quiet("agent_request").catch(() => null);
    const policy = await quiet("policy_request").catch(() => null);
    const asked = await quiet("agent_ask").catch(() => null);
    const changed = JSON.stringify(next) !== JSON.stringify(C.request) || JSON.stringify(policy) !== JSON.stringify(C.policy);
    // Keep the open form (and what the person typed) unless the agent asked something new.
    const newAsk = (asked?.at ?? null) !== (C.ask?.at ?? null);
    if (newAsk) C.ask = asked;
    if (changed || newAsk) { C.request = next; C.policy = policy; paintAll(); }
  };
  if (agentic) {
    const timer = setInterval(() => thread.isConnected ? (thread.offsetParent && checkRequest()) : clearInterval(timer), 5000);
    checkRequest();
  }
  const send = async kind => {
    const text = ask.value.trim();
    if (!text || !name || ask.disabled) return;
    const key = C.key, turn = ++C.turn;
    C.since = Date.now();
    C.review = null;
    C.proposal = null;
    C.limited = false;
    C.offline = false;
    C.busy = true;
    ask.value = "";
    C.history.push(["user", text]);
    C.status = kind === "pick" ? "Preparing a proposal…" : `Waiting for ${name}…`;
    paintAll();
    const done = () => { if (turn !== C.turn) return; C.busy = false; C.since = 0; C.history.splice(0, Math.max(0, C.history.length - 20)); paintAll(); };
    try {
      if (kind === "pick") {
        if (!S.scan) throw new Error("Scan account A first, so there is something to pick from.");
        if (S.running) throw new Error("This run is locked. Start a new plan to change the order.");
        const scope = [...S.picked];
        if (scope.length > 200 || (!scope.length && S.scan.files > 200)) {
          C.status = "Check 1–200 items in Scan first.";
          C.history.pop(); ask.value = text; done(); return;
        }
        C.original = scope;
        C.proposalScan = S.scan;
        const picked = await quiet("agent_pick", { which: S.assistant, ask: text, scope });
        if (turn !== C.turn) return;
        C.proposal = picked;
        C.history.push(["assistant", C.proposal.length ? `Proposal ready: ${n(C.proposal.length)} items.` : "I couldn't match that to anything in the scan."]);
        if (!C.proposal.length) C.proposal = null;
      } else {
        const which = S.assistant;
        const reply = (await quiet("agent_chat", { which, history: C.history, agentic })).trim();
        if (key !== C.key || which !== S.assistant || turn !== C.turn) return;
        if (which === "hermes" && ["CHECK_DRIVE", "PREVIEW_COPY_ALL"].includes(reply)) {
          const preview = reply === "PREVIEW_COPY_ALL";
          if (preview && !(await confirmFullScan())) {
            C.history.push(["assistant", "Full preview cancelled. No scan ran."]);
            C.status = "";
            done();
            return;
          }
          C.status = preview ? "Scanning all of A for a copy preview…" : "Checking accounts and local policies…";
          paintAll();
          try {
            const result = await quiet(preview ? "assistant_copy_preview" : "drive_preflight");
            const p = result.copy_preview;
            const size = bytes => bytes == null ? "unknown" : n(bytes) + " bytes";
            const details = preview
              ? `All of A · ${n(p.eligible)} eligible files · ${n(p.skipped)} skipped · ${size(p.bytes)}. Capacity ${p.fits == null ? "unknown" : p.fits ? "sufficient" : "insufficient"}. This independent preview ignores manual selections. No plan saved.`
              : `A and B are distinct. Free on B · ${size(result.destination_free)}. Local policy checks passed.`;
            C.review = { details };
            C.history.push(["assistant", details + " No Drive changes. No approval granted."]);
          } catch {
            C.history.push(["assistant", "Read-only check incomplete. Check Connect, Security Center and active tasks. No migration started."]);
          }
        } else C.history.push(["assistant", reply]);
        await checkRequest();
      }
      C.status = "";
    } catch (e) {
      if (turn !== C.turn) return;
      C.history.pop();
      ask.value = text;
      const why = String(e);
      C.limited = why.includes("usage limit");
      C.offline = why.includes("assistant offline");
      C.status = C.limited || C.offline ? "" : !S.scan && kind === "pick" ? "Scan account A first."
        : why.includes("assistant timed out") ? `${name} sent no reply in time. It may still be working: check Plan, Move and Approvals before asking again.`
        : why.includes("key refused") || why.includes("API key first") ? `${name} did not accept the saved gateway key. Fix it in Settings → Assistant. Nothing changed.`
        : "Request failed. Check the local gateway, model and API key. Your plan is unchanged.";
    }
    done();
  };
  ask.onkeydown = ev => { if (ev.key === "Enter" && !ev.shiftKey) { ev.preventDefault(); send("chat"); } };

  host.append(thread);
  if (name) host.append(el("div", { className: "composer" + (roomy ? " roomy" : "") }, askSlot, ask, status,
      el("div", { className: "actions" }, button("Send", () => send("chat"), { disabled: !name }), button("Propose selection", () => send("pick"), { disabled: !name }),
        button("Clear chat", () => {
          if (ask.disabled) return;
          C.history.length = 0; C.proposal = C.review = null; C.limited = false; ask.value = ""; C.status = ""; paintAll();
        }, { flat: true }))));
  const tracked = () => { if (!thread.isConnected) { painters.delete(tracked); return; } paint(); };
  painters.add(tracked);
  paint();
  return { ask };
}
