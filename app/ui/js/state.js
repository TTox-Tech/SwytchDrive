// What the window remembers between screens. Secrets never live here: they stay in the keychain.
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
  // Local preference only. "none" means no assistant calls at all.
  assistant: localStorage.getItem("assistant") || "none",
};

export function setAssistant(v) {
  S.assistant = v;
  localStorage.setItem("assistant", v);
  window.dispatchEvent(new Event("assistant-change"));
}
