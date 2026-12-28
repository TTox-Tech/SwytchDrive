// The assistant chat on Console. It proposes, the person applies. Replies are plain text (textContent).
import { icon, el, button, quiet, n, plural as counted, dialog, busy, listen, shellParts } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { agenticMode, chatOn, startHermes } from "../gateway.js";
import { askForm } from "../askform.js";
import { startApproved, pauseMove, resumeMove } from "./move.js";
import { clock, nextRun } from "../hours.js";
import { statusPanel } from "./specstatus.js";
import { eta } from "../eta.js";
import { liveTrace, savedTrace } from "../trace.js";
import { usageMeter } from "../usage.js";
import { brief, reason, withCode } from "../problem.js";
import { t, plural } from "../strings.js";

/** Decimal units, like Drive's storage page. */
const size = b => b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : b >= 1e3 ? `${Math.round(b / 1e3)} KB` : counted(b, "byte");

const NAMES = { hermes: "Hermes", openclaw: "OpenClaw" };

// A model reply alone never starts a full scan. Large Drives take long and load the API quota.
const confirmFullScan = () => new Promise(resolve => {
  const d = dialog({ title: t("chat.scanAll"), body: [
    el("p", {}, t("chat.scanAllText"))
  ], actions: [button(t("chat.cancel"), () => d.close()), button(t("chat.scanAllYes"), () => { d.returnValue = "scan"; d.close(); }, { primary: true })] });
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
const statusLine = () => C.status + waited() + (C.queued ? ` ${t("chat.queued", { name: NAMES[S.assistant] || t("chat.agent") })}` : "");
const tick = () => { for (const s of [...statuses]) s.isConnected ? (s.firstChild ? s.firstChild.textContent = statusLine() : null) : statuses.delete(s); };
setInterval(() => { if (!C.busy) return; tick(); if (C.live?.trace.some(s => s.status === "running")) paintAll(); }, 1000);
function useChat(key) {
  if (C.key === key) return;
  Object.assign(C, { key, chatId: null, chats: [], query: "", renaming: null, loaded: false, history: [], ask: null, queued: null, review: null, proposal: null, proposalScan: null, original: [], request: null, limited: false, status: "", busy: false });
  loadChat(null);
}

// While a reply streams in, the app sends what the assistant is doing: answer text, thinking
// (what the provider shares of it) and each tool step. Shown live, then kept with the reply.
const freshLive = () => ({ text: "", trace: [], note: "", view: liveTrace(workButton) });
let liveFrame = 0;
listen("chat-live", ({ payload: p }) => {
  if (!C.busy || !C.live || (C.chatId && p.chat !== C.chatId)) return;
  const L = C.live;
  if (p.kind === "text") L.text += p.text;
  else if (p.kind === "thinking") {
    if (L.trace.at(-1)?.kind === "thinking") L.trace.at(-1).text += p.text; else L.trace.push({ kind: "thinking", text: p.text });
  }
  else if (p.kind === "status") L.note = p.text;
  else if (p.kind === "tool") {
    let s = L.trace.findLast(x => x.id === p.id);
    if (!s) L.trace.push(s = { id: p.id, since: Date.now() });
    Object.assign(s, { kind: "tool", text: p.text, tool: p.tool, status: p.status, outcome: p.outcome, ms: p.ms });
    C.status = p.status === "running" ? `${p.text}…` : t("chat.waiting", { name: NAMES[S.assistant] });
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
/** Start Hermes from the chat and wait until it answers. */
async function startAgent(name) {
  C.status = t("agent.starting", { name }); paintAll();
  try { await startHermes(); C.offline = false; H.state = "running"; C.status = t("agent.started", { name }); }
  catch (e) { C.status = brief(e); }
  paintAll();
}
// What each agent tool did lives on one screen: a work item links there (UX-5).
const WORK_LINKS = [[/scan_source|list_folder|job_status/, "inventory", "chat.workScan"], [/draft_copy_plan|plan_from_spec|preview_copy_all/, "plan", "chat.workPlan"],
  [/request_move|pause_move/, "move", "chat.workMove"], [/verify/, "verify", "chat.workVerify"], [/polic/, "rules", "chat.workRules"],
  [/check_accounts|save_endpoint|list_setups/, "accounts", "chat.workAccounts"]];
const workButton = tool => {
  const [, screen, label] = (tool && WORK_LINKS.find(([re]) => re.test(tool))) || [];
  return screen ? el("button", { type: "button", className: "flat link", onclick: () => go(screen, { review: screen === "plan" && (tool.includes("plan_from_spec") ? "spec" : true) }) }, t(label)) : "";
};

// Chats are saved per Swytchcode account by the app (F-95). The window only shows them.
const asHistory = chat => (chat?.messages ?? []).map(m => [m.role, m.text, m.kind ?? null, m.tool ?? null, m.trace ?? null, m.took_ms ?? null]);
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
    .catch(() => { C.status = t("chat.unsaved"); paintAll(); });
}
const chatKey = () => S.assistant + (agenticMode() ? ":agentic" : "");

/** Thread and composer for the current assistant, appended to host. */
export function mountChat(host) {
  useChat(chatKey());
  const name = NAMES[S.assistant];
  const agentic = S.assistant === "hermes" && agenticMode();
  const thread = el("div", { className: "thread", role: "log", ariaLive: "polite" });
  const ask = el("textarea", { maxLength: 4000, rows: 1, disabled: !name, ariaLabel: t("chat.box") });
  const status = el("p", { role: "status", className: "small quiet row" }, el("span", {}),
    button(t("chat.stop"), () => {
      // Closes the stream, which ends the assistant's run. A step that already ran stays done.
      quiet("chat_stop").catch(() => {});
      const trace = C.live?.trace.map(s => s.status === "running" ? { ...s, status: "failed", ms: Date.now() - s.since } : s), ms = Date.now() - C.since;
      C.turn++; C.busy = false; C.since = 0; C.live = null;
      note(t("chat.stoppedReply"));
      C.history.at(-1).splice(3, 3, null, trace, ms);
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
      st === "stopped" && S.assistant === "hermes" ? el("button", { type: "button", className: "flat link", onclick: ev => busy(ev.currentTarget, () => startAgent(name)) }, t("chat.start")) : "");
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
  const say = (text, trace, ms) => el("div", { className: "msg" }, el("span", { className: "sr" }, name), savedTrace(trace, ms, workButton), el("p", {}, text));
  /** A card in the conversation: title, content, then its buttons in a row of their own. */
  const card = (label, ...kids) => el("div", { className: "box card" }, el("h2", {}, label), ...kids);

  // The move this chat started, kept as one element so a click on Pause is never lost to a repaint.
  const moveCard = el("section", { className: "box card", ariaLabel: t("chat.move") });
  const paintMove = () => {
    if (!thread.isConnected) { movePainters.delete(paintMove); return; }
    const p = S.progress ?? S.job?.progress;
    moveCard.hidden = !p?.total || !(S.running || (S.job?.resumable && p.done < p.total) || (C.moved && C.moved === C.chatId));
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
  // Follow new text only when the end is in view: reading further up is never interrupted. A new
  // message, chat or question for the person always comes into view.
  let seen = "";
  const paint = () => {
    const at = thread.scrollTop, had = thread.contains(document.activeElement) ? document.activeElement : null;
    const now = JSON.stringify([C.chatId, C.turn, C.loaded, C.request, C.policy, C.proposal?.length, C.limited, C.offline]);
    const follow = seen !== now || thread.scrollHeight - at - thread.clientHeight < 60;
    seen = now;
    thread.replaceChildren();
    paintTop();
    paintAsk();
    paintHealth();
    status.firstChild.textContent = statusLine();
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
      thread.append(el("p", {}, t("chat.noAgent")), button(t("chat.setUp"), () => go("settings", { tab: "agent" })));
      return;
    }
    const fresh = C.loaded && !C.history.length && !C.proposal;
    thread.classList.toggle("fresh", fresh);
    if (fresh) thread.append(el("div", { className: "starters" },
      el("h2", {}, t("chat.what")), el("p", { className: "quiet" }, t(agentic ? "chat.nothing" : "chat.youStart")),
      el("ul", {}, ...["storage", "copy", "changed", "rule", "space"].map(k =>
        el("li", {}, button(t(`starter.${k}`), () => { ask.value = t(`starter.${k}Ask`); ask.focus(); }, { flat: true }))))));
    if (!C.loaded) thread.append(el("p", { className: "quiet small" }, t("chat.opening")));
    // The steps of a reply are listed in its trace, so their own lines would say it twice.
    const traced = i => { while (C.history[i]?.[2] === "work" && C.history[i][3]) i++; return C.history[i]?.[4]?.length; };
    for (const [i, [w, text, kind, tool, trace, ms]] of (C.review ? C.history.slice(0, -1) : C.history).entries()) if (!(kind === "work" && tool && traced(i))) thread.append(
      kind === "work" ? el("p", { className: "work small" }, el("span", {}, text), workButton(tool))
        : w === "user" ? el("div", { className: "msg you" }, el("span", { className: "sr" }, t("chat.you")), el("p", {}, text)) : say(text, trace, ms));
    if (C.busy && C.live) {
      const L = C.live;
      L.view.update(L.trace);
      thread.append(el("div", { className: "msg live", ariaBusy: "true" }, el("span", { className: "sr" }, name),
        L.view.box,
        L.text ? el("p", {}, L.text) : !L.trace.length ? el("p", { className: "quiet" }, L.note || t("chat.working", { name })) : ""));
    }
    if (C.review) {
      thread.append(card(t("chat.result"),
        el("p", {}, C.review.details),
        el("div", { className: "actions" },
          button(t("chat.pickFiles"), () => go("inventory", { rescan: !S.scan }), { disabled: S.running }),
          button(t("nav.security"), () => go("policy", { check: true })))));
    }
    if (C.limited) {
      thread.append(card(t("chat.limit"),
        el("p", {}, t("chat.limitText")),
        el("p", {}, t("chat.limitWait"), " ", el("code", {}, "hermes fallback add"), t("chat.limitThen")),
        el("div", { className: "actions" }, button(t("agent.settings"), () => go("settings", { tab: "agent" })))));
    }
    if (C.offline) {
      const start = button(t("chat.startName", { name }), ev => busy(ev.currentTarget, () => startAgent(name)), { primary: true, disabled: S.assistant !== "hermes" });
      thread.append(card(t("chat.stopped", { name }),
        el("p", {}, t("chat.notSent")),
        el("div", { className: "actions" }, start, button(t("agent.settings"), () => go("settings", { tab: "agent" }), { flat: true }))));
    }
    // The request names the accounts of its plan. With either one signed out it can't run.
    if (C.request && S.accounts.source && S.accounts.dest) {
      const r = C.request, ch = r.changes;
      const box = card(r.summary, el("dl", {}, ...[
        ["chat.from", S.accounts.source.email], ["chat.to", [S.accounts.dest.email, S.accounts.dest.free && t("chat.free", { free: S.accounts.dest.free })].filter(Boolean).join(", ")],
        r.items_left ? ["chat.toMove", `${counted(r.items_left, "item")}, ${size(r.bytes_left)}`] : null,
        ["chat.plan", r.fingerprint]].filter(Boolean).map(([k, v]) => el("div", {}, el("dt", {}, t(k)), el("dd", {}, v)))),
        ch ? el("p", { className: "changes" }, (ch.added || ch.removed)
          ? t("chat.changes", { added: counted(ch.added, "item"), addedSize: size(ch.added_bytes), removed: counted(ch.removed, "item"), removedSize: size(ch.removed_bytes) })
          : t("chat.sameItems")) : null,
        r.large ? el("p", { className: "warn" }, t("chat.large")) : null,
        el("small", {}, t("chat.approveNote")),
        el("div", { className: "actions" },
          button(t("chat.approve"), ev => r.large ? confirmLarge(ev.currentTarget, r) : decide(ev.currentTarget, r, true), { primary: true, disabled: S.running }),
          button(t("chat.deny"), ev => decide(ev.currentTarget, r, false)),
          button(t("plan.review"), () => go("plan", { review: true }), { flat: true })));
      box.setAttribute("aria-label", t("chat.request"));
      thread.append(box);
    }
    if (C.policy) {
      const p = C.policy;
      const box = card(p.name,
        el("ul", {}, ...p.lines.map(line => el("li", {}, line))),
        el("small", {}, t("chat.policyNote")),
        el("div", { className: "actions" },
          button(t("chat.policyOn"), ev => decidePolicy(ev.currentTarget, p, true), { primary: true, disabled: S.running }),
          button(t("chat.deny"), ev => decidePolicy(ev.currentTarget, p, false)),
          button(t("chat.workRules"), () => go("rules"), { flat: true })));
      box.setAttribute("aria-label", t("chat.proposal"));
      thread.append(box);
    }
    if (C.proposal) {
      thread.append(card(t("chat.picked"),
        el("p", {}, plural("chat.pickedText", C.proposal.length, { n: n(C.proposal.length) })),
        el("div", { className: "actions" },
          button(t("chat.dismiss"), () => { C.proposal = null; paintAll(); }),
          button(t("chat.usePicked"), () => { if (S.running || C.proposalScan !== S.scan || C.original.length !== S.picked.size || C.original.some(id => !S.picked.has(id))) {
            C.proposal = null;
            C.status = t("chat.pickedStale");
            paintAll();
            return;
          }
          S.picked = new Set(C.proposal); S.plan = null; C.proposal = null; go("plan"); }, { primary: true, disabled: S.running }))));
    }
    thread.append(moveCard);
    paintMove();
    thread.scrollTop = follow ? thread.scrollHeight : at;
    if (had?.isConnected && document.activeElement !== had) had.focus({ preventScroll: true });
  };

  // Second confirmation for a large move (SE-6). The backend refuses it without this.
  const confirmLarge = (btn, r) => {
    const d = dialog({ title: t("chat.largeTitle"), body: [
      el("p", {}, t("chat.largeText", { items: counted(r.items_left, "item"), size: size(r.bytes_left), to: S.accounts.dest.email })),
      el("p", {}, t("chat.largePlan", { plan: r.fingerprint })),
    ], actions: [
      button(t("chat.cancel"), () => d.close()),
      button(t("chat.largeYes", { items: counted(r.items_left, "item") }), () => { d.close(); decide(btn, r, true, true); }, { primary: true }),
    ] });
  };
  // `seen` is the request this card drew. If the assistant replaced it since, the backend
  // refuses, and the new request is shown instead.
  const decide = (btn, seen, approve, confirmedLarge = false) => busy(btn, async () => {
    try {
      const plan = await quiet("agent_request_decide", { approve, seen, confirmedLarge });
      C.request = null;
      note(approve ? t("chat.approved", { plan: seen.fingerprint }) : t("chat.denied"), true);
      paintAll();
      if (plan) {
        const started = await startApproved(plan);
        C.moved = C.chatId;
        if (!started) note(t("chat.startsLater", { at: clock(nextRun()) }), true);
        paintAll();
      }
    } catch (e) {
      if (!C.request) { C.status = t("chat.notStarted"); paintAll(); return; }  // approved, but the start failed
      if (reason(e).includes("replaced its request")) { C.request = null; C.status = t("chat.replaced"); return checkRequest(); }
      C.request = null;
      C.status = withCode(reason(e).includes("plan changed") ? t("chat.planChanged") : t("chat.noAnswer"), e);
      paintAll();
    }
  });
  const decidePolicy = (btn, seen, activate) => busy(btn, async () => {
    try {
      const count = await quiet("policy_request_decide", { activate, seen });
      note(activate ? plural("chat.rulesOn", count) : t("chat.rulesDenied"), true);
    } catch (e) {
      if (reason(e).includes("replaced its request")) { C.policy = null; C.status = t("chat.replaced"); return checkRequest(); }
      C.status = withCode(reason(e).includes("changed") ? t("chat.rulesStale") : t("chat.rulesNoAnswer"), e);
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
    C.status = kind === "pick" ? t("chat.picking") : t("chat.waiting", { name });
    paintAll();
    const done = () => { if (turn !== C.turn) return; C.busy = false; C.since = 0; C.live = null; paintAll(); };
    try {
      if (kind === "pick") {
        if (!S.scan) throw new Error("scan first");
        if (S.running) throw new Error("move running");
        const scope = [...S.picked];
        if (scope.length > 200 || (!scope.length && S.scan.files > 200)) {
          C.status = t("chat.pickLimit");
          C.history.pop(); ask.value = text; done(); return;
        }
        C.original = scope;
        C.proposalScan = S.scan;
        const picked = await quiet("agent_pick", { which: S.assistant, ask: text, scope });
        if (turn !== C.turn) return;
        C.proposal = picked;
        note(C.proposal.length ? plural("chat.pickedNote", C.proposal.length, { n: n(C.proposal.length) }) : t("chat.pickedNone"), !!C.proposal.length);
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
          if (C.history[mine]?.[0] === "user") C.history[mine][1] = sent ?? t("chat.keyRemoved");
          note(t("chat.keyTaken"), true);
        }
        const reply = turnResult.reply.trim();
        if (which === "hermes" && ["CHECK_DRIVE", "PREVIEW_COPY_ALL"].includes(reply)) {
          const preview = reply === "PREVIEW_COPY_ALL";
          if (preview && !(await confirmFullScan())) {
            note(t("chat.scanCancelled"));
            C.status = "";
            done();
            return;
          }
          C.status = preview ? t("chat.scanning") : t("chat.checking");
          paintAll();
          try {
            const result = await quiet(preview ? "assistant_copy_preview" : "drive_preflight");
            const p = result.copy_preview;
            const details = preview
              ? [plural("chat.previewFiles", p.eligible, { n: n(p.eligible), size: p.bytes == null ? t("chat.unknownSize") : size(p.bytes) }), p.skipped ? plural("chat.previewSkipped", p.skipped, { n: n(p.skipped) }) : "", t(p.fits == null ? "chat.fitUnknown" : p.fits ? "chat.fits" : "chat.fitsNot"), t("chat.noPlan")].filter(Boolean).join(" ")
              : [t("chat.checked"), result.destination_free == null ? t("chat.fitUnknown") : t("chat.destFree", { free: size(result.destination_free) })].join(" ");
            C.review = { details };
            note(details, true);
          } catch {
            note(t("chat.checkFailed"));
          }
        } else C.history.push(["assistant", reply, null, null, turnResult.trace, turnResult.took_ms]);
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
      C.status = C.limited || C.offline ? "" : withCode(why.includes("scan first") ? t("chat.scanFirst") : why.includes("move running") ? t("chat.moveRunning")
        : why.includes("assistant timed out") ? t("chat.timedOut", { name })
        : why.includes("key refused") || why.includes("API key first") ? t("chat.keyRefused", { name })
        : t("chat.failedSend"), e);
    }
    done();
  };
  ask.onkeydown = ev => { if (ev.key === "Enter" && !ev.shiftKey) { ev.preventDefault(); send("chat"); } };

  // Saved chats, newest first, each with the last thing done in it. They take the place of the conversation.
  const side = el("section", { className: "chats", ariaLabel: t("chat.saved") });
  const when = iso => { const d = new Date(iso); return isNaN(d) ? "" : d.toDateString() === new Date().toDateString() ? d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : d.toLocaleDateString([], { day: "numeric", month: "short" }); };
  const removeChat = c => {
    const d = dialog({ title: t("chat.remove"), body: [
      el("p", {}, el("strong", {}, c.title)),
      el("p", { className: "quiet small" }, t("chat.removeText")),
    ], actions: [button(t("chat.removeYes"), async () => {
      d.close();
      try { await quiet("chat_delete", { id: c.id }); if (c.id === C.chatId) newChat(); await refreshChats(); }
      catch { C.status = t("chat.removeFailed"); paintAll(); }
    }), button("Keep", () => d.close(), { primary: true })] });
  };
  const search = el("input", { type: "search", placeholder: t("chat.search"), ariaLabel: t("chat.search"), autocomplete: "off", spellcheck: false, value: C.query ?? "" });
  let searchTimer;
  search.oninput = () => { clearTimeout(searchTimer); searchTimer = setTimeout(() => { C.query = search.value.trim(); refreshChats(); }, 200); };
  const rename = async (c, title) => {
    C.renaming = null;
    if (title.trim() && title.trim() !== c.title) {
      try { await quiet("chat_rename", { id: c.id, title }); }
      catch { C.status = t("chat.titleRule"); }
    }
    await refreshChats();
  };
  const row = c => {
    const current = c.id === C.chatId;
    if (C.renaming === c.id) {
      const input = el("input", { type: "text", value: c.title, maxLength: 80, ariaLabel: t("chat.title") });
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
        el("button", { type: "button", className: "flat", ariaLabel: t("chat.renameName", { title: c.title }), title: t("chat.rename"), disabled: C.busy, onclick: () => { C.renaming = c.id; paintAll(); } }, icon("edit", 14)),
        el("button", { type: "button", className: "flat", ariaLabel: t("chat.removeName", { title: c.title }), title: t("chat.removeHere"), disabled: C.busy, onclick: () => removeChat(c) }, icon("close", 14))));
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
    empty.textContent = C.query ? t("chat.noMatch") : t("chat.empty");
  };
  const sendButton = button(t("chat.send"), () => send("chat"), { disabled: !name });
  const pickButton = button(t("chat.suggest"), () => send("pick"), { disabled: !name, flat: true, title: t("chat.suggestTitle") });
  const composer = el("div", { className: "composer" }, ask, el("div", { className: "composerfoot" }, health, status, el("div", { className: "actions" }, usageMeter(), pickButton, sendButton)));
  host.classList.add("chat");
  host.append(top, statusPanel(), thread, askSlot, composer, side);
  const tracked = () => { if (!thread.isConnected) { painters.delete(tracked); return; } paint(); paintSide(); };
  painters.add(tracked);
  movePainters.add(paintMove);
  paint();
  paintSide();
  return { ask };
}
