// What the window remembers between screens. Secrets never live here: they stay in the keychain.
import { invoke } from "./vendor/tauri/core.js";
export const S = {
  doctor: null,          // { cli, token }
  accounts: { source: null, dest: null },
  scan: null,            // { files, size, restricted, top }
  nodes: new Map(),      // id -> scanned node
  picked: new Set(),     // ids the user ticked in Inventory
  per: {},              // method per top folder id, overrides mode
  mode: "copy",          // plan method: copy (default: A keeps everything, B needs no review) | transfer
  plan: null,            // last PlanView
  job: null,             // last JobView
  running: false,        // a move is running in this window
  progress: null,        // last progress event
  approvalsWaiting: 0,
  // The agent and mode live in the app's settings.json, so the app, CLI and agent tools see
  // them too (F-102). "none" means no assistant calls at all.
  assistant: "none",
  view: "agentic",       // agentic (chat) | manual (screens only). Not `mode`: that is the plan method above.
};

// Read once before any screen draws. Older windows kept both in localStorage: bring them over
// once. If the app can't answer, the local copy keeps the window usable.
const localAgent = localStorage.getItem("assistant"), localMode = localStorage.getItem("assistant-mode");
let saved = await invoke("app_settings").catch(() => null);
if (saved && !saved.stored && (localAgent || localMode))
  saved = await invoke("save_app_settings", { agent: localAgent, mode: localMode === "manual" ? "manual" : null }).catch(() => saved);
S.assistant = saved?.agent ?? localAgent ?? "none";
S.view = saved?.mode ?? (localMode === "manual" ? "manual" : "agentic");
S.privateNames = !!saved?.private_names;
S.sharedDrives = !!saved?.shared_drives;

function keep(agent, mode) {
  if (agent) localStorage.setItem("assistant", agent);
  if (mode) localStorage.setItem("assistant-mode", mode);
  invoke("save_app_settings", { agent, mode }).catch(() => {});
  window.dispatchEvent(new Event("assistant-change"));
}
export function setAssistant(v) {
  S.assistant = v;
  keep(v, null);
}
export function setMode(v) {
  S.view = v === "manual" ? "manual" : "agentic";
  keep(null, S.view);
}

/** What Google says is signed in now. A different account makes the last scan and plan useless. */
export function useAccounts(got) {
  if (S.accounts.source?.email !== got.source?.email || S.accounts.dest?.email !== got.dest?.email) {
    S.scan = S.plan = null;
    S.nodes.clear();
    S.picked.clear();
    S.per = {};
  }
  S.accounts = got;
}
