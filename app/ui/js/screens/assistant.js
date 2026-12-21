// The assistant chat on Console. It proposes, the person applies. Replies are plain text (textContent).
import { icon, el, button, quiet, n, plural as counted, dialog, busy, listen, shellParts } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { agenticMode, chatOn } from "../gateway.js";
import { askForm } from "../askform.js";
import { startApproved, pauseMove, resumeMove } from "./move.js";
import { statusPanel } from "./specstatus.js";
import { eta } from "../eta.js";
import { t, plural } from "../strings.js";

/** Decimal units, like Drive's storage page. */
const size = b => b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : b >= 1e3 ? `${Math.round(b / 1e3)} KB` : counted(b, "byte");

const NAMES = { hermes: "Hermes", openclaw: "OpenClaw" };

// A model reply alone never starts a full scan. Large Drives take long and load the API quota.
const confirmFullScan = () => new Promise(resolve => {
  const d = dialog({ title: "Scan all of A?", body: [
    el("p", {}, "The agent asked for a read-only preview of everything in account A. This lists every file and can take a long time on a large Drive. Nothing is copied and no plan is saved.")
  ], actions: [button("Cancel", () => d.close()), button("Scan all of A", () => { d.returnValue = "scan"; d.close(); }, { primary: true })] });
  d.returnValue = "";
  d.addEventListener("close", () => resolve(d.returnValue === "scan"), { once: true });
});
// One conversation per assistant and mode. It keeps running while another screen is open.
// Each mounted view registers a painter; any change repaints every view that is still attached.
const C = { key: null, turn: 0 };
const painters = new Set();
const paintAll = () => { for (const p of [...painters]) p(); };
// While a reply is pending, every status line shows how long it has been waiting.
const statuses = new Set();
const waited = () => C.busy && C.since ? ` ${Math.round((Date.now() - C.since) / 1000)} s` : "";
const tick = () => { for (const s of [...statuses]) s.isConnected ? (s.firstChild ? s.firstChild.textContent = C.status + waited() : null) : statuses.delete(s); };
setInterval(() => { if (!C.busy) return; tick(); if ([...(C.live?.steps.values() ?? [])].some(st => st.status === "running")) paintAll(); }, 1000);
function useChat(key) {
  if (C.key === key) return;
  Object.assign(C, { key, chatId: null, chats: [], query: "", renaming: null, loaded: false, history: [], ask: null, queued: null, review: null, proposal: null, proposalScan: null, original: [], request: null, limited: false, status: "", busy: false });
  loadChat(null);
}

// While a reply streams in, the app sends what the assistant is doing: answer text, thinking
// (when the provider shares it) and each tool step. Shown live, then replaced by the saved reply.
const freshLive = () => ({ text: "", thinking: "", steps: new Map(), note: "", open: false });
let liveFrame = 0;
listen("chat-live", ({ payload: p }) => {
  if (!C.busy || !C.live || (C.chatId && p.chat !== C.chatId)) return;
  const L = C.live;
  if (p.kind === "text") L.text += p.text;
  else if (p.kind === "thinking") L.thinking += p.text;
  else if (p.kind === "status") L.note = p.text;
  else if (p.kind === "tool") {
    L.steps.set(p.id || p.tool, { label: p.label || p.tool, tool: p.tool, status: p.status, since: L.steps.get(p.id || p.tool)?.since ?? Date.now() });
    if (p.status === "running") C.status = `${p.label || p.tool}…`;
  }
  if (!liveFrame) liveFrame = requestAnimationFrame(() => { liveFrame = 0; paintAll(); });
});

// The app pushes two things (F-103): "agent-files" when the agent asks for something (a move,
// policies, a form) or a background task changes, and "agent-health" when the agent's local
// server comes up or goes away. No screen polls for them any more.
const H = { state: null };
quiet("readiness").then(r => { H.state ??= r.agent; paintAll(); }).catch(() => {});
listen("agent-health", ({ payload }) => { H.state = payload; if (payload === "running" && C.offline) C.offline = false; paintAll(); });
// Counts arrive several times a second while a move runs: only its card is redrawn for them.
const movePainters = new Set();
for (const name of ["progress", "finished", "failed", "paused-until"]) listen(name, () => queueMicrotask(() => {
  if (name !== "progress") return paintAll();
  for (const p of [...movePainters]) p();
}));
const watchers = new Set();
listen("agent-files", () => { for (const w of [...watchers]) w(); });
/** Start Hermes from the chat and wait up to 45 s for its port. */
async function startAgent(name) {
  C.status = `Starting ${name}…`; paintAll();
  try {
    await quiet("start_hermes", { agentic: true });
    for (let i = 0; i < 45; i++) {
      if (await quiet("agent_port_open", { which: S.assistant }).catch(() => false)) { C.offline = false; H.state = "running"; C.status = `${name} is running.`; paintAll(); return; }
      await new Promise(resolve => setTimeout(resolve, 1000));
    }
    C.status = `${name} did not start. Check Settings → Assistant.`;
  } catch { C.status = `Could not start ${name}. Check Settings → Assistant.`; }
  paintAll();
}
// What each agent tool did lives on one screen: a work item links there (UX-5).
const WORK_LINKS = [[/scan_source|list_folder|job_status/, "inventory", "Open Scan"], [/draft_copy_plan|preview_copy_all/, "plan", "Open Plan"],
  [/request_move|pause_move/, "move", "Open Move"], [/verify/, "verify", "Open Verify"], [/polic/, "studio", "Open Policies"],
  [/check_accounts|save_endpoint|list_setups/, "accounts", "Open Connect"]];
const workButton = tool => {
  const [, screen, label] = (tool && WORK_LINKS.find(([re]) => re.test(tool))) || [];
  return screen ? el("button", { type: "button", className: "flat link", onclick: () => go(screen, { review: screen === "plan" }) }, label) : "";
};

// Chats are saved per Swytchcode account by the app (F-95). The window only shows them.
const asHistory = chat => (chat?.messages ?? []).map(m => [m.role, m.text, m.kind ?? null, m.tool ?? null]);
async function refreshChats() {
  const query = C.query || null;
  const list = await quiet("chat_list", { query }).catch(() => null);
  if (list && query === (C.query || null)) C.chats = list;
  paintAll();
}
/** Open a saved chat (null: the one open last). Ignored while a reply is pending. */
export async function loadChat(id) {
  if (C.busy) return;
  const key = C.key;
  const chat = await quiet("chat_open", { id }).catch(() => null);
  if (key !== C.key || C.busy) return;
  Object.assign(C, { listing: false, chatId: chat?.id ?? null, history: asHistory(chat), loaded: true, review: null, proposal: null, limited: false, offline: false, status: "" });
  await refreshChats();
}
export function newChat() {
  if (C.busy) return;
  Object.assign(C, { listing: false, chatId: null, history: [], review: null, proposal: null, limited: false, offline: false, status: "" });
  paintAll();
}
/** Something the app said or did in this chat. work=true puts it on the chat's timeline. */
function note(text, work = false) {
  C.history.push(["assistant", text, work ? "work" : null]);
  const key = C.key;
  // Notes are saved in order, and a new chat gets its id before the next message is sent.
  C.saving = (C.saving ?? Promise.resolve()).then(() => quiet("chat_note", { id: C.chatId, agent: S.assistant, text, work }))
    .then(id => { if (key === C.key) { C.chatId = id; refreshChats(); } })
    .catch(() => { C.status = "This message was not saved. Check the data folder."; paintAll(); });
}
const chatKey = () => S.assistant + (agenticMode() ? ":agentic" : "");

/** Thread and composer for the current assistant, appended to host. */
export function mountChat(host) {
  useChat(chatKey());
  const name = NAMES[S.assistant];
  const agentic = S.assistant === "hermes" && agenticMode();
  const thread = el("div", { className: "thread", role: "log", ariaLive: "polite" });
  const ask = el("textarea", { maxLength: 4000, rows: 1, disabled: !name, ariaLabel: "Message the assistant" });
  const status = el("p", { role: "status", className: "small quiet row" }, el("span", {}),
    button("Stop", () => {
      // Closes the stream, which ends the assistant's run. A step that already ran stays done.
      quiet("chat_stop").catch(() => {});
      C.turn++; C.busy = false; C.since = 0; C.live = null;
      note("Stopped. Nothing new was approved; check Move and Approvals for anything already requested.");
      C.status = ""; paintAll(); ask.focus();
    }));
  statuses.add(status);
  // Agent health (UX-3): one dot above the message box, from the app's own check.
  const health = el("p", { className: "health small" });
  const paintHealth = () => {
    const st = agentic ? H.state : null;
    health.hidden = C.busy || !name || !st || st === "off";
    if (health.hidden) return;
    health.dataset.state = st;
    health.replaceChildren(el("span", { className: "dot", ariaHidden: "true" }),
      el("span", {}, t(st === "running" ? "chat.ready" : "chat.stopped", { name })),
      st === "stopped" && S.assistant === "hermes" ? el("button", { type: "button", className: "flat link", onclick: ev => busy(ev.currentTarget, () => startAgent(name)) }, "Start") : "");
  };
  // ask_person: a short form docked right above the message box. Answering sends a message.
  const askSlot = el("div", {});
  let askShown = null;
  const paintAsk = () => {
    if (askShown === C.ask) return;
    askShown = C.ask;
    askSlot.replaceChildren(...(C.ask ? [askForm(C.ask, { name,
      onAnswer: async text => {
        await quiet("agent_ask_clear").catch(() => {});
        C.ask = null;
        // The agent may still be finishing its turn: keep the answer and send it when it ends.
        if (C.busy) C.queued = text; else { ask.value = text; send("chat"); }
        paintAll();
      },
      onDismiss: async () => { await quiet("agent_ask_clear").catch(() => {}); C.ask = null; paintAll(); ask.focus(); } })] : []));
  };
  // The side of the page shows who is speaking; a screen reader hears it.
  const say = text => el("div", { className: "msg" }, el("span", { className: "sr" }, name), el("p", {}, text));
  /** A card in the conversation: title, content, then its buttons in a row of their own. */
  const card = (label, ...kids) => el("div", { className: "box card" }, el("h2", {}, label), ...kids);

  // The move this chat started, kept as one element so a click on Pause is never lost to a repaint.
  const moveCard = el("section", { className: "box card", ariaLabel: t("chat.move") });
  const paintMove = () => {
    if (!thread.isConnected) { movePainters.delete(paintMove); return; }
    const p = S.progress ?? S.job?.progress;
    moveCard.hidden = !p?.total || !(S.running || S.job?.resumable || (C.moved && C.moved === C.chatId));
    if (moveCard.hidden) return;
    const pct = Math.floor((p.done / p.total) * 100), finished = !S.running && p.done >= p.total;
    const key = `${S.running} ${finished}`;
    if (moveCard.dataset.key !== key) {
      moveCard.dataset.key = key;
      moveCard.replaceChildren(
        el("div", { className: "moveline" }, el("h2", {}), el("span", { className: "quiet num" }), el("span", { className: "quiet left" })),
        el("div", { className: "track", role: "progressbar", ariaLabel: t("chat.move"), "aria-valuemin": 0, "aria-valuemax": 100 }, el("div", { className: "fill" })),
        el("p", { className: "small quiet" }),
        el("div", { className: "actions" },
          S.running ? button(t("chat.pause"), ev => busy(ev.currentTarget, pauseMove))
            : finished ? button(t("chat.verify"), () => go("verify"), { primary: true })
              : button(t("chat.resume"), ev => busy(ev.currentTarget, async () => { await resumeMove(); paintAll(); }), { primary: true }),
          button(t("chat.details"), () => go("move"), { flat: true })));
    }
    const [line, bar, note] = moveCard.children, [title, count, left] = line.children;
    title.textContent = t(finished ? "chat.finished" : S.running ? "chat.copied" : "chat.paused", { pct });
    count.textContent = t("chat.items", { done: n(p.done), total: n(p.total) });
    left.textContent = S.running ? eta() ?? "" : "";
    bar.setAttribute("aria-valuenow", pct);
    bar.firstChild.style.width = `${pct}%`;
    note.textContent = [p.waiting ? plural("chat.held", p.waiting) : "", p.failed ? plural("chat.failed", p.failed) : ""].filter(Boolean).join(" ");
    note.hidden = !note.textContent;
  };

  // Title and state of the open chat.
  const { end } = shellParts();
  const title = el("h1", { id: "screen-title" }), state = el("span", { className: "quiet small" });
  const chatsButton = button(t("chat.chats"), () => { C.listing = !C.listing; paintAll(); if (C.listing) search.focus(); }, { flat: true });
  const top = el("header", { className: "chattop" }, title, state, el("div", { className: "actions" }, chatsButton, end));
  const chatState = () => {
    const p = S.progress;
    if (C.request && S.accounts.source && S.accounts.dest) return t("chat.stateApprove");
    if (C.policy) return t("chat.stateDecide");
    if (C.ask) return t("chat.stateAsk");
    if (C.limited) return t("chat.stateLimit");
    if (C.offline) return t("chat.stateOffline");
    if (C.busy) return t("chat.stateBusy");
    if (S.running) return t("chat.stateCopying");
    return C.moved && C.moved === C.chatId && p?.total && p.done >= p.total ? t("chat.stateDone") : "";
  };
  const paintTop = () => {
    title.textContent = C.listing ? t("chat.chats") : C.chats.find(c => c.id === C.chatId)?.title ?? t("chat.new");
    state.textContent = C.listing ? "" : chatState();
    chatsButton.setAttribute("aria-pressed", String(!!C.listing));
    side.hidden = !C.listing;
    for (const part of [thread, askSlot, composer]) part.hidden = !!C.listing;
    ask.placeholder = !name ? "" : t(C.ask ? "chat.hintAsk" : S.running ? "chat.hintMove" : C.history.length ? "chat.hintReply" : "chat.hintNew");
  };
  const paint = () => {
    thread.replaceChildren();
    paintTop();
    paintAsk();
    paintHealth();
    status.firstChild.textContent = C.status + waited() + (C.queued ? ` · Your answer is queued and sends when ${name || "the agent"} finishes.` : "");
    status.lastChild.hidden = !C.busy;
    status.hidden = !C.busy && !C.status && !C.queued;
    sendButton.hidden = pickButton.hidden = C.busy;
    pickButton.hidden ||= !S.scan;
    ask.disabled = !name || C.busy;
    if (!C.busy && C.queued && name) {
      const text = C.queued;
      C.queued = null;
      ask.value = text;
      queueMicrotask(() => send("chat"));
    }
    if (!name) {
      thread.append(el("p", {}, "Ask about a move or propose a file selection."), button("Set up an agent", () => go("settings", { tab: "agent" })));
      return;
    }
    const fresh = C.loaded && !C.history.length && !C.proposal;
    thread.classList.toggle("fresh", fresh);
    if (fresh) thread.append(el("div", { className: "starters" },
      el("h2", {}, t("chat.what")), el("p", { className: "quiet" }, t(agentic ? "chat.nothing" : "chat.youStart")),
      el("ul", {}, ...["copy", "storage", "changed", "rule", "space"].map(k =>
        el("li", {}, button(t(`starter.${k}`), () => { ask.value = t(`starter.${k}Ask`); ask.focus(); }, { flat: true }))))));
    if (!C.loaded) thread.append(el("p", { className: "quiet small" }, "Opening your last chat…"));
    for (const [w, text, kind, tool] of (C.review ? C.history.slice(0, -1) : C.history)) thread.append(
      kind === "work" ? el("p", { className: "work small" }, el("span", {}, text), workButton(tool))
        : w === "user" ? el("div", { className: "msg you" }, el("span", { className: "sr" }, t("chat.you")), el("p", {}, text)) : say(text));
    if (C.busy && C.live) {
      const L = C.live;
      const steps = [...L.steps.values()];
      const thinking = L.thinking ? el("details", { className: "thinking", open: L.open, ontoggle: ev => { L.open = ev.currentTarget.open; } },
        el("summary", {}, "Thinking"), el("p", {}, L.thinking)) : "";
      thread.append(el("div", { className: "msg live", ariaBusy: "true" }, el("span", { className: "sr" }, name),
        steps.length ? el("ul", { className: "steps" }, ...steps.map(st => el("li", { className: st.status },
          el("span", { className: "dot", ariaHidden: "true" }),
          el("span", {}, st.label), st.status === "running" ? el("small", {}, ` ${Math.round((Date.now() - st.since) / 1000)} s`) : ""))) : "",
        thinking,
        L.text ? el("p", {}, L.text) : !steps.length && !L.thinking ? el("p", { className: "quiet" }, L.note || `${name} is working on it…`) : ""));
    }
    if (C.review) {
      thread.append(card("SwytchDrive · Read-only result",
        el("p", {}, C.review.details),
        el("small", {}, "No Drive changes. No approval granted."),
        el("div", { className: "actions" },
          button("Review inventory", () => go("inventory", { rescan: !S.scan }), { disabled: S.running }),
          button("Safety check", () => go("security")))));
    }
    if (C.limited) {
      thread.append(card("Model usage limit",
        el("p", {}, "Your model provider refused more requests for now (HTTP 429). Your plan and files are unchanged."),
        el("p", {}, "Wait for the limit to reset, or add a second model in a terminal: ", el("code", {}, "hermes fallback add"),
          " (or switch with ", el("code", {}, "hermes model"), "). Then restart the agent in Settings."),
        el("div", { className: "actions" }, button("Agent settings", () => go("settings", { tab: "agent" })))));
    }
    if (C.offline) {
      const start = button(`Start ${name}`, ev => busy(ev.currentTarget, () => startAgent(name)), { primary: true, disabled: S.assistant !== "hermes" });
      thread.append(card(t("chat.stopped", { name }),
        el("p", {}, t("chat.notSent")),
        el("div", { className: "actions" }, start, button("Assistant settings", () => go("settings", { tab: "assistant" }), { flat: true }))));
    }
    // The request names the accounts of its plan. With either one signed out it can't run.
    if (C.request && S.accounts.source && S.accounts.dest) {
      const r = C.request, ch = r.changes;
      const box = card(r.summary, el("dl", {}, ...[
        ["chat.from", S.accounts.source.email], ["chat.to", [S.accounts.dest.email, S.accounts.dest.free && t("chat.free", { free: S.accounts.dest.free })].filter(Boolean).join(", ")],
        r.items_left ? ["chat.toMove", `${counted(r.items_left, "item")}, ${size(r.bytes_left)}`] : null,
        ["chat.plan", r.fingerprint]].filter(Boolean).map(([k, v]) => el("div", {}, el("dt", {}, t(k)), el("dd", {}, v)))),
        ch ? el("p", { className: "changes" }, (ch.added || ch.removed)
          ? `Since the plan you last started (${ch.previous}): ${counted(ch.added, "item")} added (${size(ch.added_bytes)}), ${counted(ch.removed, "item")} removed (${size(ch.removed_bytes)}).`
          : `Same items as the plan you last started (${ch.previous}), with different settings.`) : null,
        r.large ? el("p", { className: "warn" }, "Large move: over 10 GB or 10,000 items. Approve asks you to confirm once more.") : null,
        el("small", {}, t("chat.approveNote")),
        el("div", { className: "actions" },
          button("Approve and start", ev => r.large ? confirmLarge(ev.currentTarget, r) : decide(ev.currentTarget, true), { primary: true, disabled: S.running }),
          button("Deny", ev => decide(ev.currentTarget, false)),
          button(t("plan.review"), () => go("plan", { review: true }), { flat: true })));
      box.setAttribute("aria-label", "Move request");
      thread.append(box);
    }
    if (C.policy) {
      const box = card(C.policy.name,
        el("ul", {}, ...C.policy.lines.map(line => el("li", {}, line))),
        el("small", {}, t("chat.policyNote")),
        el("div", { className: "actions" },
          button(t("chat.policyOn"), ev => decidePolicy(ev.currentTarget, true), { primary: true, disabled: S.running }),
          button("Deny", ev => decidePolicy(ev.currentTarget, false)),
          button("Open Policies", () => go("studio", { tab: "Policies" }), { flat: true })));
      box.setAttribute("aria-label", "Policy proposal");
      thread.append(box);
    }
    if (C.proposal) {
      thread.append(card("Proposed selection",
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
    thread.append(moveCard);
    paintMove();
    thread.scrollTop = thread.scrollHeight;
  };

  // Second confirmation for a large move (SE-6). The backend refuses it without this.
  const confirmLarge = (btn, r) => {
    const d = dialog({ title: "Start a large move?", body: [
      el("p", {}, `This moves ${counted(r.items_left, "item")} (${size(r.bytes_left)}) into B. It can take days and uses B's storage.`),
      el("p", {}, `Plan ${r.fingerprint}. Originals stay in A.`),
    ], actions: [
      button("Cancel", () => d.close()),
      button(`Yes, move ${counted(r.items_left, "item")}`, () => { d.close(); decide(btn, true, true); }, { primary: true }),
    ] });
  };
  const decide = (btn, approve, confirmedLarge = false) => busy(btn, async () => {
    try {
      const fingerprint = C.request?.fingerprint ?? "";
      const plan = await quiet("agent_request_decide", { approve, confirmedLarge });
      C.request = null;
      note(approve ? `Approved the move · plan ${fingerprint}. Starting it.` : "Denied the move request. Nothing moved.", true);
      paintAll();
      if (plan) { await startApproved(plan); C.moved = C.chatId; paintAll(); }
    } catch (e) {
      if (!C.request) { C.status = t("chat.notStarted"); paintAll(); return; }  // approved, but the start failed
      C.request = null;
      C.status = String(e).includes("plan changed") ? "The plan changed after the request. Review it on Plan; nothing moved." : "Could not record your answer. Nothing moved.";
      paintAll();
    }
  });
  const decidePolicy = (btn, activate) => busy(btn, async () => {
    try {
      const count = await quiet("policy_request_decide", { activate });
      note(activate ? `Activated ${count} ${count === 1 ? "policy" : "policies"}${C.policy?.name ? ` (${C.policy.name})` : ""}. They apply to the next plan.` : "Denied the policy proposal. Nothing changed.", true);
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
    const watcher = () => thread.isConnected ? checkRequest() : watchers.delete(watcher);
    watchers.add(watcher);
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
    C.live = freshLive();
    C.busy = true;
    ask.value = "";
    const mine = C.history.push(["user", text]) - 1;
    C.status = kind === "pick" ? "Preparing a proposal…" : `Waiting for ${name}…`;
    paintAll();
    const done = () => { if (turn !== C.turn) return; C.busy = false; C.since = 0; C.live = null; paintAll(); };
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
        note(C.proposal.length ? `Proposed a selection of ${n(C.proposal.length)} items.` : "I couldn't match that to anything in the scan.", !!C.proposal.length);
        if (!C.proposal.length) C.proposal = null;
      } else {
        const which = S.assistant;
        await C.saving;
        const turnResult = await quiet("agent_chat", { which, chat: C.chatId, text, agentic });
        if (key !== C.key || which !== S.assistant || turn !== C.turn) return;
        C.chatId = turnResult.chat;
        if (turnResult.keys_removed) {
          // Show what was really saved and sent: the message with the key taken out (SE-4).
          const saved = await quiet("chat_open", { id: C.chatId }).catch(() => null);
          const sent = saved?.messages.filter(m => m.role === "user").pop()?.text;
          if (C.history[mine]?.[0] === "user") C.history[mine][1] = sent ?? "[message with a key removed]";
          note("Took a key out of your message before it was sent. Use the key card for keys: it saves them in this computer's keychain and the agent never sees them.", true);
        }
        const reply = turnResult.reply.trim();
        if (which === "hermes" && ["CHECK_DRIVE", "PREVIEW_COPY_ALL"].includes(reply)) {
          const preview = reply === "PREVIEW_COPY_ALL";
          if (preview && !(await confirmFullScan())) {
            note("Full preview cancelled. No scan ran.");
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
            note(details + " No Drive changes. No approval granted.", true);
          } catch {
            note("Read-only check incomplete. Check your accounts, the safety check and active tasks. No migration started.");
          }
        } else C.history.push(["assistant", reply, null]);
        refreshChats();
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

  // Saved chats, newest first, each with the last thing done in it. They take the place of the conversation.
  const side = el("section", { className: "chats", ariaLabel: "Saved chats" });
  const when = iso => { const d = new Date(iso); return isNaN(d) ? "" : d.toDateString() === new Date().toDateString() ? d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : d.toLocaleDateString([], { day: "numeric", month: "short" }); };
  const removeChat = c => {
    const d = dialog({ title: "Remove this chat?", body: [
      el("p", {}, el("strong", {}, c.title)),
      el("p", { className: "quiet small" }, "Removes the conversation from this device. Plans, moves, approvals and the audit log are not changed."),
    ], actions: [button("Remove chat", async () => {
      d.close();
      try { await quiet("chat_delete", { id: c.id }); if (c.id === C.chatId) newChat(); await refreshChats(); }
      catch { C.status = "Could not remove that chat."; paintAll(); }
    }), button("Keep", () => d.close(), { primary: true })] });
  };
  const search = el("input", { type: "search", placeholder: "Search chats", ariaLabel: "Search chats", autocomplete: "off", spellcheck: false, value: C.query ?? "" });
  let searchTimer;
  search.oninput = () => { clearTimeout(searchTimer); searchTimer = setTimeout(() => { C.query = search.value.trim(); refreshChats(); }, 200); };
  const rename = async (c, title) => {
    C.renaming = null;
    if (title.trim() && title.trim() !== c.title) {
      try { await quiet("chat_rename", { id: c.id, title }); }
      catch { C.status = "A chat title is 1 to 80 characters."; }
    }
    await refreshChats();
  };
  const row = c => {
    const current = c.id === C.chatId;
    if (C.renaming === c.id) {
      const input = el("input", { type: "text", value: c.title, maxLength: 80, ariaLabel: "Chat title" });
      input.onkeydown = ev => { if (ev.key === "Enter") { ev.preventDefault(); rename(c, input.value); } else if (ev.key === "Escape") { ev.preventDefault(); C.renaming = null; paintAll(); } };
      input.onblur = () => { if (C.renaming === c.id) rename(c, input.value); };
      queueMicrotask(() => { input.focus(); input.select(); });
      return el("li", { className: "current renaming" }, input);
    }
    return el("li", { className: current ? "current" : "" },
      el("button", { type: "button", className: "flat open", ariaCurrent: current ? "true" : null, disabled: C.busy, onclick: () => loadChat(c.id), title: c.title },
        el("span", { className: "title" }, c.title),
        el("small", {}, c.last_work || (c.messages ? counted(c.messages, "message") : "")), el("small", { className: "when" }, when(c.updated))),
      el("span", { className: "rowacts" },
        el("button", { type: "button", className: "flat", ariaLabel: `Rename chat: ${c.title}`, title: "Rename", disabled: C.busy, onclick: () => { C.renaming = c.id; paintAll(); } }, icon("edit", 14)),
        el("button", { type: "button", className: "flat", ariaLabel: `Remove chat: ${c.title}`, title: "Remove from this device", disabled: C.busy, onclick: () => removeChat(c) }, icon("close", 14))));
  };
  const list = el("ul", {});
  const empty = el("p", { className: "quiet small" });
  const create = button(t("chat.new"), () => { newChat(); ask.focus(); }, { primary: true });
  side.append(el("div", { className: "chatshead" }, search, create), list, empty);
  const paintSide = () => {
    create.disabled = C.busy;
    // Don't repaint the list under an open rename box (it would lose what is typed).
    if (C.renaming && list.querySelector(".renaming")) return;
    list.replaceChildren(...C.chats.map(row));
    empty.hidden = !!C.chats.length;
    empty.textContent = C.query ? "No chat matches." : "Your chats are saved here, per Swytchcode account.";
  };
  const sendButton = button(t("chat.send"), () => send("chat"), { disabled: !name });
  const pickButton = button(t("chat.suggest"), () => send("pick"), { disabled: !name, flat: true, title: t("chat.suggestTitle") });
  const composer = el("div", { className: "composer" }, ask, el("div", { className: "composerfoot" }, health, status, el("div", { className: "actions" }, pickButton, sendButton)));
  host.classList.add("chat");
  host.append(top, statusPanel(), thread, askSlot, composer, side);
  const tracked = () => { if (!thread.isConnected) { painters.delete(tracked); return; } paint(); paintSide(); };
  painters.add(tracked);
  movePainters.add(paintMove);
  paint();
  paintSide();
  return { ask };
}
