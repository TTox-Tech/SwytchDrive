// 10. Assistant drawer. It proposes, the person applies. Replies are plain text (textContent).
import { $, el, button, quiet, n } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";

const NAMES = { hermes: "Hermes", openclaw: "OpenClaw" };
const history = [];
let proposal = null;

export function openAssistant() {
  const d = $("#drawer");
  const name = NAMES[S.assistant];
  const thread = el("div", { className: "thread", role: "log", ariaLive: "polite" });
  const paint = () => {
    thread.replaceChildren();
    if (!name) {
      thread.append(el("p", {}, "No assistant selected."), button("Open settings", () => { d.close(); go("settings", { tab: "assistant" }); }));
      return;
    }
    if (!history.length && !proposal) thread.append(el("p", { className: "quiet" }, "Ask how to change this plan. I can propose changes, but I can't run them."));
    for (const [who, text] of history) thread.append(el("p", { className: `msg ${who === "user" ? "you" : ""}` }, who === "user" ? `You: ${text}` : text));
    if (proposal) {
      thread.append(el("div", { className: "inset" },
        el("span", { className: "label" }, "Proposed selection"),
        el("p", {}, `${n(proposal.length)} items from the scan match. Only IDs that exist in the scan are kept.`),
        el("div", { className: "actions" },
          button("Dismiss", () => { proposal = null; paint(); }),
          button("Apply to plan", () => { proposal.forEach(id => S.picked.add(id)); proposal = null; d.close(); go("plan"); }, { primary: true, disabled: S.running }))));
    }
    thread.scrollTop = thread.scrollHeight;
  };

  const ask = el("textarea", { placeholder: name ? "Message, e.g. move only my Photos folder first" : "No assistant selected", disabled: !name, ariaLabel: "Message the assistant" });
  const status = el("p", { role: "status", className: "small quiet" });
  const send = async kind => {
    const text = ask.value.trim();
    if (!text || !name) return;
    ask.value = "";
    history.push(["user", text]);
    paint();
    status.textContent = kind === "pick" ? "Preparing a proposal…" : "Waiting for the assistant…";
    try {
      if (kind === "pick") {
        if (!S.scan) throw new Error("Scan account A first, so there is something to pick from.");
        if (S.running) throw new Error("This run is locked. Start a new plan to change the order.");
        proposal = await quiet("agent_pick", { which: S.assistant, ask: text, url: null, key: null });
        history.push(["assistant", proposal.length ? `Proposal ready: ${n(proposal.length)} items.` : "I couldn't match that to anything in the scan."]);
        if (!proposal.length) proposal = null;
      } else {
        history.push(["assistant", await quiet("agent_chat", { which: S.assistant, history })]);
      }
      status.textContent = "";
    } catch (e) {
      history.pop();
      status.textContent = `The assistant is unavailable. Your plan is unchanged. (${e.message ?? e})`;
    }
    paint();
  };
  ask.onkeydown = ev => { if (ev.key === "Enter" && !ev.shiftKey) { ev.preventDefault(); send("chat"); } };

  d.replaceChildren(
    el("div", { className: "dialoghead" },
      el("div", {}, el("h2", { id: "drawer-title" }, "Assistant"), el("span", { className: "sub" }, name ? `${name} / Proposal only` : "Off")),
      button("Close", () => d.close(), { flat: true, ico: "close" })),
    thread,
    el("div", { className: "composer" }, ask, status,
      el("div", { className: "actions" }, button("Propose selection", () => send("pick"), { disabled: !name }), button("Send", () => send("chat"), { disabled: !name }))));
  paint();
  if (!d.open) d.showModal();
  (name ? ask : $("button", thread))?.focus();
}
