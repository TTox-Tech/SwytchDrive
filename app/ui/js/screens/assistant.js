// 10. Assistant drawer. It proposes, the person applies. Replies are plain text (textContent).
import { $, icon, el, button, quiet, n } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";

const NAMES = { hermes: "Hermes", openclaw: "OpenClaw" };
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
  if (d.dataset.agent === S.assistant) return;
  d.dataset.agent = S.assistant;
  const history = [];
  let proposal = null, proposalScan = null;
  const name = NAMES[S.assistant];
  const thread = el("div", { className: "thread", role: "log", ariaLive: "polite" });
  const paint = () => {
    thread.replaceChildren();
    if (!name) {
      thread.append(el("p", {}, "Ask about a move or propose a file selection."), button("Set up Hermes", () => go("settings", { tab: "assistant" })));
      return;
    }
    if (!history.length && !proposal) thread.append(
      el("p", { className: "quiet" }, "Chat shares your messages and job counts. File proposals also share names and sizes with your gateway."),
      ...[["Explain my plan", "Explain my job counts and any pending decisions."],
        ["Review risks", "What should I check before approving a copy or transfer?"],
        ["Troubleshoot", "Explain likely causes of the failed count. Separate assumptions from facts."]].map(([label, prompt]) =>
        button(label, () => { ask.value = prompt; ask.focus(); }, { flat: true })),
      button("Draft a rule", () => go("studio", { tab: "Assistant" })));
    for (const [who, text] of history) thread.append(el("p", { className: `msg ${who === "user" ? "you" : ""}` }, who === "user" ? `You: ${text}` : text));
    if (proposal) {
      thread.append(el("div", { className: "inset" },
        el("span", { className: "label" }, "Proposed selection"),
        el("p", {}, `${n(proposal.length)} items from the scan match. Only IDs that exist in the scan are kept.`),
        el("div", { className: "actions" },
          button("Dismiss", () => { proposal = null; paint(); }),
          button("Apply to plan", () => { if (S.running || proposalScan !== S.scan) {
            proposal = null;
            status.textContent = "The scan changed or a move started. Request a new selection.";
            paint();
            return;
          }
          proposal.forEach(id => S.picked.add(id)); proposal = null; go("plan"); }, { primary: true, disabled: S.running }))));
    }
    thread.scrollTop = thread.scrollHeight;
  };

  const ask = el("textarea", { maxLength: 4000, placeholder: name ? "Message, e.g. move only my Photos folder first" : "No assistant selected", disabled: !name, ariaLabel: "Message the assistant" });
  const status = el("p", { role: "status", className: "small quiet" });
  const send = async kind => {
    const text = ask.value.trim();
    if (!text || !name || ask.disabled) return;
    if (kind === "pick") proposal = null;
    ask.disabled = true;
    ask.value = "";
    history.push(["user", text]);
    paint();
    status.textContent = kind === "pick" ? "Preparing a proposal…" : "Waiting for the assistant…";
    try {
      if (kind === "pick") {
        if (!S.scan) throw new Error("Scan account A first, so there is something to pick from.");
        if (S.running) throw new Error("This run is locked. Start a new plan to change the order.");
        proposalScan = S.scan;
        proposal = await quiet("agent_pick", { which: S.assistant, ask: text, url: null, key: null });
        history.push(["assistant", proposal.length ? `Proposal ready: ${n(proposal.length)} items.` : "I couldn't match that to anything in the scan."]);
        if (!proposal.length) proposal = null;
      } else {
        history.push(["assistant", await quiet("agent_chat", { which: S.assistant, history })]);
      }
      status.textContent = "";
    } catch (e) {
      history.pop();
      ask.value = text;
      status.textContent = !S.scan && kind === "pick" ? "Scan account A first." : "Request failed. Check the local gateway, model and API key. Your plan is unchanged.";
    }
    history.splice(0, Math.max(0, history.length - 20));
    ask.disabled = false;
    paint();
  };
  ask.onkeydown = ev => { if (ev.key === "Enter" && !ev.shiftKey) { ev.preventDefault(); send("chat"); } };

  d.replaceChildren(
    el("div", { className: "dialoghead" },
      el("div", {}, el("h2", { id: "drawer-title", className: "row" }, icon("cube", 22), name || "Hermes"), el("span", { className: "sub" }, name ? "Proposal only" : "Not configured")),
      button("Collapse", openAssistant, { flat: true, ico: "right" })),
    thread);
  if (name) d.append(el("div", { className: "composer" }, ask, status,
      el("div", { className: "actions" }, button("Propose selection", () => send("pick"), { disabled: !name }), button("Send", () => send("chat"), { disabled: !name }),
        button("Clear chat", () => {
          if (ask.disabled) return;
          history.length = 0; proposal = null; ask.value = ""; status.textContent = ""; paint();
        }, { flat: true }))));
  paint();
}
