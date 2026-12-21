// Every sentence the window shows, in one place (UX-9), so a second language is one more table.
// Values are plain text: callers put them in with textContent like any other string. `{name}`
// is filled from the vars passed to t(); a key ending in ".one"/".other" is chosen by plural().
// Screens move here one at a time; tests/ui_strings.py keeps the ones not moved yet from growing.

const en = {
  // Shell: index.html, the rail and the header.
  "shell.skip": "Skip to workspace",
  "shell.settings": "Settings",
  "shell.settingsTitle": "Settings · Alt+8",
  "shell.toggleNav": "Toggle sidebar",
  "shell.trail": "Migration",
  "shell.noPlan": "No plan yet",
  "shell.steps": "Migration steps",
  "shell.view": "View",
  "shell.governed": "Governed by Swytchcode",
  "shell.workspace": "Workspace",
  "shell.groupMigration": "Migration",
  "shell.groupGovernance": "Governance",
  "shell.held": "Items held for approval",
  "view.agentic": "Agentic",
  "view.manual": "Manual",
  "view.agenticTitle": "Chat with the agent; every move waits for your Approve",
  "view.manualTitle": "No chat: the spec wizard and the screens",

  // Desktop notifications: counts only, never names.
  "notify.approval": "Approval needed",
  "notify.held.one": "{n} item held for your approval.",
  "notify.held.other": "{n} items held for your approval.",
  "notify.finished": "Move finished",
  "notify.finishedBody": "{done} of {total} items. Verify the results.",
  "notify.paused": "Move paused",
  "notify.pausedBody": "{done} of {total} items done. The checkpoint is saved.",
  "notify.pausedFailedBody": "{done} of {total} items done, {failed} failed. The checkpoint is saved.",
  "notify.dailyLimit": "Google's daily copy limit. It starts again by itself while SwytchDrive is open.",
  "notify.stopped": "Move stopped",
  "notify.stoppedBody": "Open SwytchDrive to see why. Nothing in A was changed.",

  // Move screen: read access left behind after a copy (F-158).
  "move.sharesLeft.one": "B can still read {n} of A's originals through a share this move made. Run `swytchdrive setup` so Swytchcode can remove it, then resume the move.",
  "move.sharesLeft.other": "B can still read {n} of A's originals through shares this move made. Run `swytchdrive setup` so Swytchcode can remove them, then resume the move.",

  // Settings › Storage endpoints (UX-7). Names, buckets and regions are shown as typed.
  "specPlan.build": "Build plan",
  "specPlan.again": "Plan again",
  "specPlan.counts": "{items} to copy ({size}). {skipped} skipped. Nothing has changed yet.",
  "specPlan.serverSide": "Route: server-side copy inside the provider. No bytes pass through this machine.",
  "specPlan.streamed": "Route: streamed through this machine. Reads {read} from the source and writes {write}; verify reads {verify} back.",
  "specPlan.skip": "Skipped {key}: {why}",
  "specPlan.hash": "plan {hash}",
  "specPlan.start": "Approve and start the copy with this command. It checks the hash, so an edited plan needs a new approval.",
  "specPlan.copyCmd": "Copy command",
  "specPlan.copied": "Command copied.",
  "storage.label": "Storage endpoints",
  "storage.sub": "Saved buckets and folders, their keys and approval",
  "storage.none": "No saved storage endpoints. Add one where you pick account A or B.",
  "storage.colKeys": "Keys",
  "storage.keysSaved": "Saved in keychain",
  "storage.keysMissing": "Missing",
  "storage.keysNone": "None needed",
  "storage.approved": "Approved",
  "storage.notApproved": "Not approved",
  "storage.test": "Test connection",
  "storage.approve": "Approve as destination",
  "storage.unapprove": "Remove approval",
  "storage.forget": "Forget",
  "storage.forgetConfirm": "Forget {name}? Its saved settings, keys and approval go. Nothing in the storage changes.",
  "storage.forgetYes": "Forget {name}",
  "storage.cancel": "Cancel",
  "storage.forgotten": "{name} forgotten.",
  "storage.testing": "Testing {name}…",
  "storage.tested.one": "{name}: connected. Listed {n} object{more}; {read}. Nothing was written.",
  "storage.tested.other": "{name}: connected. Listed {n} objects{more}; {read}. Nothing was written.",
  "storage.readOk": "read one object's first byte",
  "storage.readNone": "nothing to read yet",
  "storage.nowApproved": "{name} is an approved destination. Copies to it still need your Approve.",
  "storage.nowUnapproved": "{name} is no longer an approved destination. Copies to it are blocked.",
  "storage.addKeys": "Add keys",
  "storage.replaceKeys": "Replace keys",
  "storage.saveKeys": "Save to keychain",
  "storage.forgetKeys": "Forget keys",
  "storage.keysEmpty": "Type the key first.",
  "storage.keysStored": "Keys for {name} saved in this computer's keychain.",
  "storage.keysForgotten": "Keys for {name} removed from the keychain.",
  "storage.explain": "Only approved destinations can receive copies; Swytchcode blocks the rest. Approval is yours alone: the agent cannot change it.",
  "agent.codePageOpened": "The OpenAI page opened in your browser. Enter this code there:",

  // Time left on the Move screen.
  "eta.underMinute": "Under a minute left",
  "eta.minutes": "About {m} min left",
  "eta.hours": "About {h} h {m} min left",

  // Key cards: secrets go to the keychain only.
  "keys.accessKeyId": "Access key ID",
  "keys.accessKeyIdHint": "From your provider's console: the public half.",
  "keys.secretKey": "Secret access key",
  "keys.secretKeyHint": "Shown once when the key was made.",
  "keys.saved": "Saved in this computer's keychain. Never sent to the agent or kept in the chat.",
  "keys.bothOrNeither": "Enter both the access key ID and the secret access key, or neither.",
  "keys.gcsLabel": "Service account key (JSON)",
  "keys.gcsHint": "Paste the whole key file.",
  "keys.sasLabel": "Shared access signature",
  "keys.sasHint": "From the container's Shared access tokens.",
  "keys.azureKeyLabel": "Storage account key",
  "keys.azureKeyHint": "Storage account → Access keys.",
  "keys.for": "Keys for {name}",
  "keys.fillOrSkip": "Keys for {name}: fill them in, or skip.",

  // The agent's questions, drawn above the message box.
  "ask.chooseOne": "Choose one",
  "ask.none": "None",
  "ask.yes": "Yes",
  "ask.no": "No",
  "ask.checking": "Checking what is already set up…",
  "ask.stillChecking": "Still checking what is set up. Try again in a moment.",
  "ask.send": "Send answer",
  "ask.skip": "Skip",

  // Start fresh / Welcome back.
  "fresh.title": "Start fresh?",
  "fresh.welcome": "Welcome back",
  "fresh.keep": "Keep these accounts",
  "fresh.start": "Start fresh",
  "fresh.signingOut": "Signing out of Google…",
  "fresh.failed": "Could not reset. Check access and retry.",
  "fresh.connected": "Still connected from last time:",
  "fresh.noneConnected": "No Google account is connected.",
  "fresh.unfinished": "A move is unfinished. Keep these accounts to resume it.",
  "fresh.explain": "Start fresh signs both Google accounts (Drive and Gmail) out of SwytchDrive. Nothing in Google is changed.",
  "fresh.swytchcode": "Also sign out of Swytchcode",

  // Console.
  "console.title": "Console",
  "console.hint": "Approve covers one exact plan. The policy pack still checks every call.",
  "console.manual": "Describe the move once: source, destination, scope and rules. The plan, Approve and the report all follow this spec.",
  "console.agentic": "The agent checks what is set up, asks for what is missing, scans and drafts. Moves wait for your Approve.",
  "console.stopped": "A move stopped part way · {pct}% done.",
  "console.chatOnly": "The agent answers and proposes selections. You start every move.",
  "console.resume": "Resume on Move",
  "console.conversation": "Conversation",

  // Rail, step pills and screen names.
  "nav.console": "Console",
  "nav.accounts": "Connect",
  "nav.inventory": "Scan",
  "nav.plan": "Plan",
  "nav.move": "Move",
  "nav.verify": "Verify",
  "nav.approvals": "Approvals",
  "nav.log": "Audit log",
  "nav.studio": "Policy Studio",
  "nav.security": "Security Center",
  "nav.power": "Power Play",
  "nav.withKey": "{label} · Alt+{key}",
  "step.state": "{label} · {state}",
  "step.done": "done",
  "step.next": "next",
  "step.later": "later",

  // Keyboard shortcuts, in Settings › Device and behind "?".
  "shortcuts.title": "Keyboard shortcuts",
  "shortcuts.console": "Console",
  "shortcuts.screens": "Connect, Scan, Plan, Move, Verify, Approvals, Audit log, Settings",
  "shortcuts.agent": "Show or hide the agent panel",
  "shortcuts.pause": "Pause or resume the move",
  "shortcuts.retry": "Retry failed items on Move",
  "shortcuts.escape": "Close a dialog or the agent panel",
  "shortcuts.list": "This list",
  "shortcuts.never": "No shortcut approves or starts anything. Those always need a click on a reviewed dialog.",
};

const tables = { en };
const lang = tables[document.documentElement.lang] ? document.documentElement.lang : "en";
const rules = new Intl.PluralRules(lang);

/** The sentence for `key`, with `{name}` filled from vars. A missing key shows the key itself. */
export function t(key, vars = {}) {
  const text = tables[lang][key] ?? en[key];
  if (text === undefined) { console.warn(`missing string ${key}`); return key; }
  return text.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
}

/** t() for a count: picks `${key}.one` or `${key}.other` by the language's plural rules. */
export function plural(key, n, vars = {}) {
  const form = `${key}.${rules.select(n)}`;
  return t(form in tables[lang] || form in en ? form : `${key}.other`, { n, ...vars });
}

/** Fill static markup: data-t sets the text, data-t-label/-title set those attributes. */
export function applyStrings(root = document) {
  for (const node of root.querySelectorAll("[data-t]")) node.textContent = t(node.dataset.t);
  for (const node of root.querySelectorAll("[data-t-label]")) node.setAttribute("aria-label", t(node.dataset.tLabel));
  for (const node of root.querySelectorAll("[data-t-title]")) node.title = t(node.dataset.tTitle);
}

export const strings = en;
