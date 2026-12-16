// Rehearsal data never enters S.scan, the planner, agent requests or the policy pack.
import { el, button, chip, head, table, metrics, notice, quiet, say, meter, dialog, busy } from "../ui.js";
import { go } from "../app.js";
import { S } from "../state.js";

const templates = [
  { name: "Financial records", folder: "Finance", type: "PDF", action: "Any", effect: "Review" },
  { name: "Keep private photos", folder: "Private", type: "Any", action: "Transfer", effect: "Block" },
  { name: "Review spreadsheets", folder: "", type: "XLSX", action: "Any", effect: "Review" },
];
const samples = [
  ["Finance/Tax", "Return.pdf", 2], ["Finance", "Budget.xlsx", 4],
  ["Photos/Private", "Portrait.jpg", 8], ["Photos/Travel", "Beach.jpg", 6],
  ["Projects", "Brief.docx", 1], ["Projects/Media", "Preview.mp4", 84],
];
const choices = {
  type: ["Any", "PDF", "XLSX", "JPG", "DOCX", "MP4"],
  action: ["Any", "Copy", "Transfer"],
  effect: ["Review", "Block"],
};
let draft = { ...templates[0] };
let raw = null;

const text = (value, onchange, label) => el("input", { type: "text", maxLength: 80, value, ariaLabel: label, oninput: e => onchange(e.target.value) });
const dropdown = (label, options, value, change) => el("select", { ariaLabel: label, onchange: e => change(e.target.value) },
  ...options.map(x => el("option", { selected: x === value }, x)));
const field = (label, control) => el("label", { className: "draftField" }, el("span", { className: "label" }, label), control);
const panel = (title, ...children) => el("section", { className: "box workPanel" }, el("h2", {}, title), ...children);
const jump = tab => () => go("studio", { tab });
const disabled = { disabled: true, title: "Unavailable in this preview" };
const format = value => JSON.stringify(value, null, 2);

function valid(v) {
  return v && typeof v === "object" && Object.keys(v).length === 5 &&
    typeof v.name === "string" && v.name.trim() && v.name.length <= 80 &&
    typeof v.folder === "string" && v.folder.length <= 80 &&
    Object.entries(choices).every(([key, values]) => values.includes(v[key]));
}

function readDraft() {
  let value;
  try { value = raw === null ? draft : JSON.parse(raw); } catch { return false; }
  if (!valid(value)) return false;
  draft = { ...value };
  raw = null;
  return true;
}

const selection = new Set([0, 1, 2]);
const methods = samples.map((_, i) => i === 2 ? "Transfer" : "Copy");
const destinations = samples.map(([path]) => path);
let saved;
function decision(i) {
  const [folder, file] = samples[i];
  if (methods[i] === "Exclude") return "Excluded";
  if (methods[i] === "Review") return "Review";
  if (draft.action !== "Any" && draft.action !== methods[i]) return "No match";
  if (!folder.toLowerCase().includes(draft.folder.trim().toLowerCase())) return "No match";
  if (draft.type !== "Any" && !file.toUpperCase().endsWith("." + draft.type)) return "No match";
  return draft.effect;
}

function simulate(main) {
  const results = samples.map((_, i) => decision(i));
  main.append(metrics(["Block", "Review", "Excluded", "No match"].map(x => [x, results.filter(r => r === x).length])),
    panel(draft.name, el("p", {}, describe()), el("p", { className: "quiet" }, "Six synthetic files. A non-match gives no permission. Exclude and Review are held out before rule evaluation."),
      table(["Sample file", "Method", "Outcome"], samples.map(([path, name], i) => [
        path + "/" + name, methods[i], chip(({ Block: "bad", Review: "pending" })[results[i]] ?? "info", results[i]),
      ]), "Draft outcomes"),
      el("div", { className: "actions" }, button("Rehearse migration", jump("Walkthrough"), { primary: true }), button("Edit sample actions", () => go("rehearsal")), button("Check real inventory", jump("Impact")))));
}

// Each visit begins a new walkthrough. No approval or job object is shared with live screens.
function walkthrough(main) {
  const outcomes = samples.map((_, i) => decision(i));
  const queued = samples.map((_, i) => i).filter(i => outcomes[i] === "No match");
  const steps = ["Review", "Progress", "Verification", "Report"];
  const stage = el("div", { className: "demoStage" });
  let step = 0;
  function show() {
    const current = steps[step];
    const done = step === 1 ? Math.ceil(queued.length / 2) : step > 1 ? queued.length : 0;
    const next = button(["Confirm sample scope", "Finish simulation", "View sample report", "Replay"][step],
      () => { step = (step + 1) % steps.length; show(); stage.focus(); }, { primary: true });
    stage.replaceChildren(
      el("div", { className: "demoSteps" }, ...steps.map((label, i) =>
        el("span", { className: "label", ariaCurrent: step === i ? "step" : null }, String(i + 1).padStart(2, "0") + "  " + label))),
      metrics([["Examples", samples.length], ["Held out", samples.length - queued.length], ["In scope", queued.length], ["Simulated", done]]),
      panel("Sample " + current.toLowerCase(),
        el("p", {}, [
          "Only non-matches enter this example. Review, blocked and excluded files stay out. No real approval is issued.",
          "Illustrative checkpoint. No files are being copied or transferred.",
          "These are sample outcomes. No hashes were read from Drive.",
          "Illustrative summary only. Real evidence is available from the audit log after a live run.",
        ][step]),
        step === 1 ? meter("Sample progress", done, queued.length || 1, done + " of " + queued.length) : null,
        step === 3 ? el("textarea", { className: "draftJSON", readOnly: true, ariaLabel: "Sample report", value: format({
          simulation: true, source: "Six synthetic examples", simulated: done, held: samples.length - queued.length,
          copy: queued.filter(i => methods[i] === "Copy").length, transfer: queued.filter(i => methods[i] === "Transfer").length,
          liveOperations: 0,
        }) }) : table(["File", "Method", "Status"], samples.map(([, file], i) => {
          const index = queued.indexOf(i);
          const status = index < 0 ? outcomes[i] : step === 0 ? "Proposed" :
            step === 1 ? (index < done ? "Placed" : "Waiting") : "Sample match";
          return [file, methods[i], chip(index < 0 ? "pending" : "info", status)];
        }), "Simulated items"),
        el("div", { className: "actions" }, next, button("Back to draft", jump("Builder")))));
  }
  stage.tabIndex = -1;
  main.append(stage);
  show();
}

function describe() {
  return [draft.effect, draft.action === "Any" ? "copy and transfer" : draft.action.toLowerCase(),
    "for", draft.type === "Any" ? "all file types" : draft.type + " files",
    draft.folder.trim() ? "in paths containing “" + draft.folder.trim() + "”." : "in every folder."].join(" ");
}

async function persistRule(rule, operation, revision) {
  try {
    await quiet("studio_update", { rule, operation, revision });
    if (operation !== "save") S.plan = null;
    go("studio", { tab: operation === "save" ? "History" : "Policies" });
  } catch (err) {
    say(String(err), true);
  }
}

function confirmRule(rule, operation, revision, inverse) {
  const label = inverse ? (inverse === "activate" ? "Restore restriction" : "Undo activation") : operation === "activate" ? "Activate locally" : "Retire locally";
  const d = dialog({ title: label + "?", body: [
    el("h3", {}, rule.name),
    el("p", {}, [rule.folder || "Every folder", rule.type, rule.action, rule.effect].join(" · ")),
    el("p", {}, "This affects every future Drive plan on this device, including CLI plans. Existing plans must be rebuilt. Review holds matching files out of the plan. Retiring a rule removes that restriction."),
    el("p", {}, "The Swytchcode pack stays unchanged. No migration starts."),
  ], actions: [button("Cancel", () => d.close()), button(label, () => {
    d.close();
    persistRule(rule, operation, revision);
  }, { primary: true })] });
}

async function impact(main) {
  const select = [...S.picked];
  const rule = { ...draft };
  main.append(panel(rule.name, el("p", {}, describe()), notice("Checks file names and source paths in your last scan. Rules apply to future plans across both the desktop app and CLI.")));
  if (!select.length || !S.scan) {
    main.append(notice("Select files in Inventory before reviewing a local rule.", "", button("Open inventory", () => go("inventory"))));
    return;
  }
  const scan = S.scan;
  try {
    const report = await quiet("studio_preview", { rule, select, copy: S.mode === "copy", per: S.per });
    if (!main.isConnected || scan !== S.scan) return;
    main.append(metrics([["Selected roots", select.length], ["Eligible now", report.before], ["New holds", report.held], ["Remaining", report.after]]),
      panel("Selection impact",
        el("p", {}, "First 25 exclusions, including existing holds. No file contents are read."),
        report.sample.length ? table(["Path", "Reason"], report.sample, "Excluded files") : notice("No exclusions in this selection."),
        el("div", { className: "actions" }, button("Edit draft", jump("Builder")),
          button("Review activation", () => confirmRule(rule, "activate", report.revision), { primary: true, disabled: S.running }))));
  } catch {
    main.append(notice("Cannot preview this selection. Check the rule and refresh Inventory.", "error"));
  }
}

function assistantDraft(main) {
  let provider = S.assistant === "openclaw" ? "OpenClaw" : "Hermes";
  const input = el("textarea", { rows: 4, maxLength: 2000, placeholder: "Require review for financial PDFs before transfer." });
  const output = el("div", { role: "status" });
  const generate = button("Generate draft", ev => busy(ev.currentTarget, async () => {
    if (!input.value.trim()) { output.textContent = "Describe the rule first."; return; }
    output.textContent = "Waiting for " + provider + "…";
    try {
      const suggested = await quiet("studio_suggest", { which: provider, instruction: input.value });
      if (!valid(suggested)) throw new Error();
      output.replaceChildren(el("pre", {}, format(suggested)), button("Load into builder", () => {
        draft = { ...suggested }; raw = null; jump("Builder")();
      }));
    } catch { output.textContent = "No usable draft. Check the gateway and API key or use a template."; }
  }), { primary: true });
  main.append(panel("Request a policy draft", el("p", { className: "quiet" }, "Only your instructions go to the configured gateway. Leave account details out. Review the suggestion before loading it."),
    field("Provider", dropdown("Provider", ["Hermes", "OpenClaw"], provider, v => { provider = v; })),
    field("Instructions", input), el("div", { className: "actions" }, generate, button("Use a template", jump("Templates"))), output));
}

function editor(main, json, library) {
  const error = el("p", { role: "alert", className: "draftError" });
  const summary = el("p", { className: "draftSummary" }, describe());
  const update = key => value => { draft[key] = value; summary.textContent = describe(); };
  const fields = json ? el("textarea", { className: "draftJSON", ariaLabel: "Draft JSON", spellcheck: false,
    value: raw ?? format(draft), maxLength: 4096, oninput: e => { raw = e.target.value; } }) :
    el("div", { className: "draftGrid" }, field("Rule name", text(draft.name, update("name"), "Rule name")),
      field("Folder path contains", text(draft.folder, update("folder"), "Folder path contains")),
      ...[["type", "File type"], ["action", "Applies to"], ["effect", "Decision"]].map(([key, label]) =>
        field(label, dropdown(label, choices[key], draft[key], update(key)))));
  const submit = fn => () => {
    if (!readDraft()) {
      error.textContent = "Check the name, folder and choices. Use the five fields from a template.";
      return;
    }
    error.textContent = "";
    fn();
  };
  main.append(panel(json ? "Local draft JSON" : "Rule builder",
    json ? el("p", { className: "quiet" }, "Paste a Studio draft here. This format cannot be installed as Swytchcode policy JSON.") : summary,
    fields, error, el("div", { className: "actions" },
      button("Simulate", submit(jump("Simulator")), { primary: true }),
      button("Save version", submit(() => persistRule({ ...draft }, "save", library.revision)), { disabled: !library }),
      json ? button("Check draft", submit(() => say("Draft fields are valid."))) : button("Assistant draft", jump("Assistant")),
      button("Check inventory", submit(jump("Impact"))))));
}

export const studio = {
  hint: "Saved versions are encrypted on this device. Activation requires review.",
  async render(main, { tab = "Builder" } = {}) {
    const navigate = name => {
      if (["Builder", "Simulator", "Impact"].includes(name) && raw !== null && !readDraft()) {
        say("Fix the JSON or load a template first.", true);
        return;
      }
      jump(name)();
    };
    main.append(head("Policy Studio", chip("info", "Drive planner"), "Local restrictions · Check the installed pack under Policies",
      button("New rule", () => { draft = { name: "", folder: "", type: "Any", action: "Any", effect: "Review" }; raw = null; jump("Builder")(); })),
      el("div", { className: "tabset", role: "group", ariaLabel: "Studio sections" },
        ...["Builder", "JSON", "Templates", "Simulator", "Impact", "History", "Policies"].map(name =>
          el("button", { ariaPressed: String(name === tab), onclick: () => navigate(name) }, name))));
    const library = await quiet("studio_library").catch(() => null);
    if (!main.isConnected) return;
    if (!library) main.append(notice("Local library unavailable. Check your keychain before saving.", "error"));
    if (tab === "Assistant") {
      assistantDraft(main);
    } else if (tab === "Impact") {
      if (readDraft()) await impact(main);
      else main.append(notice("Complete the draft first.", "", button("Edit draft", jump("Builder"))));
    } else if (tab === "Walkthrough") {
      walkthrough(main);
    } else if (tab === "Policies") {
      if (library) main.append(panel("Active local rules",
        library.undo ? button("Undo last rule change", () => confirmRule(library.undo[0], "rollback", library.revision, library.undo[1]), { disabled: S.running }) : null,
        ...library.active.map(r => el("div", { className: "draftLine" },
          el("div", {}, el("h3", {}, r.name), el("small", {}, [r.folder || "Every folder", r.type, r.action, r.effect].join(" · "))),
          button("Retire", () => confirmRule(r, "retire", library.revision), { disabled: S.running }))),
        library.active.length ? null : notice("No additional local restrictions.")));
      const result = el("p", { role: "status" });
      const rules = await quiet("rules").catch(() => null);
      main.append(panel("Bundled policies", el("p", {}, "Workspace enforcement has not been checked."),
        rules?.length ? table(["Effect", "Policy"], rules.map(r => [r.effect, r.text || r.id]), "Bundled template") : notice("Bundled policies unavailable."),
        button("Validate installed pack", ev => busy(ev.currentTarget, async () => {
          try {
            await quiet("studio_validate");
            result.textContent = "Installed pack matches this build. CLI policies match. Local schema and policy tests passed. Workspace policies remain unverified.";
          } catch { result.textContent = "Validation failed. Check setup and installed policy changes."; }
        })), result));
    } else if (tab === "Simulator") {
      if (readDraft()) simulate(main);
      else main.append(notice("Complete the draft before simulation.", "", button("Edit draft", jump("Builder"))));
    } else if (tab === "Templates" || tab === "History") {
      const history = tab === "History";
      const items = history ? (library?.versions ?? []) : templates;
      main.append(panel(history ? "Recent encrypted versions · up to 20" : "Start from a template",
        el("p", { className: "quiet" }, "Loading replaces the editor contents. Save any changes first."),
        ...items.map(v => el("div", { className: "draftLine" },
          el("div", {}, el("h3", {}, v.name), el("small", {}, [v.folder || "All folders", v.type, v.action, v.effect].join(" · ")),
            history ? el("details", {}, el("summary", {}, "Compare with editor"),
              ...Object.keys(templates[0]).map(k => el("p", { className: "small" }, k + " · " + (v[k] || "All") + " → " + (draft[k] || "All")))) : null),
          button(history ? "Restore" : "Use template", () => { draft = { ...v }; raw = null; jump("Builder")(); }))),
        items.length ? null : notice("Save a version in the builder to compare or restore it here.")));
    } else editor(main, tab === "JSON", library);
  },
};

export const rehearsal = {
  hint: "Sample changes stay in memory. This screen cannot create a migration.",
  render(main) {
    const refresh = () => go("rehearsal", { focus: false });
    const actions = ["Copy", "Transfer", "Review", "Exclude"];
    const bulk = method => () => { selection.forEach(i => { methods[i] = method; }); refresh(); };
    const selected = [...selection];
    main.append(head("Bulk actions", chip("pending", "Sample data"), "One example file per folder · No account access",
      button("Inventory", () => go("inventory")), button("Test against draft", jump("Simulator"), { primary: true })),
      metrics([["Selected", selection.size], ["Selected MB", selected.reduce((sum, i) => sum + samples[i][2], 0)],
        ["Transfer", methods.filter(x => x === "Transfer").length], ["Excluded", methods.filter(x => x === "Exclude").length]]),
      el("div", { className: "box" }, el("div", { className: "bulk" },
        button("Select all", () => { samples.forEach((_, i) => selection.add(i)); refresh(); }),
        button("Invert", () => { samples.forEach((_, i) => selection.has(i) ? selection.delete(i) : selection.add(i)); refresh(); }),
        ...actions.map(action => button(action, bulk(action), { disabled: !selection.size }))),
      table(["Source", "Action", "Destination in B"], samples.map(([path, name], i) => [
        el("label", { className: "row" }, el("input", { type: "checkbox", checked: selection.has(i), ariaLabel: path,
          onchange: e => { if (e.target.checked) selection.add(i); else selection.delete(i); refresh(); } }),
          el("span", {}, path, el("br"), el("small", {}, name))),
        dropdown("Action for " + path, actions, methods[i], v => { methods[i] = v; refresh(); }),
        text(destinations[i], v => { destinations[i] = v; }, "Destination for " + path),
      ]), "Sample folder methods"),
      el("div", { className: "bulk" },
        button("Save preset", () => { saved = { methods: [...methods], destinations: [...destinations], selected }; refresh(); say("Preset saved for this session."); }),
        button("Restore preset", () => {
          selection.clear();
          saved.selected.forEach(i => selection.add(i));
          samples.forEach((_, i) => { methods[i] = saved.methods[i]; destinations[i] = saved.destinations[i]; });
          refresh();
        }, { disabled: !saved }), button("Apply to Drive", null, disabled))),
      notice("Selections control bulk editing. The simulator checks all six examples using source paths. Destination fields are illustrative."));
  },
};

export const security = {
  hint: "Local session overview. Verify workspace policies independently before a real run.",
  async render(main) {
    const rules = await quiet("rules").catch(() => null);
    const line = (label, status, action, target, opts) => el("div", { className: "draftLine" },
      el("div", {}, el("h3", {}, label), el("small", {}, status)), button(action, () => go(target, opts)));
    const evidence = el("p", { role: "status" }, "Checks local rules and reads both Drive profiles. No files are listed.");
    const check = button("Run read-only checks", ev => busy(ev.currentTarget, async () => {
      evidence.textContent = "Checking the installed pack, write lists and Drive identities…";
      try {
        const result = await quiet("drive_preflight");
        const space = result.destination_free == null ? "Quota unavailable" :
          (result.destination_free / 2 ** 30).toFixed(2) + " GiB free on B";
        evidence.textContent = [result.workspace, result.production ? "Production mode" : "Production mode unconfirmed",
          "Local pack and Drive schema passed", "Job and cleanup lists empty", "Two distinct Drive accounts", space].join(" · ");
      } catch {
        evidence.textContent = "Checks incomplete. Review the installed pack, active jobs and both account connections.";
      }
    }), { disabled: S.running });
    main.append(head("Security Center", chip("info", "Session snapshot"), "Last known app state · Refresh checks on demand"),
      metrics([["Accounts", [S.accounts.source, S.accounts.dest].filter(Boolean).length + " / 2"],
        ["Bundled policies", rules?.length ?? "—"], ["Selected roots", S.picked.size], ["Running here", S.running ? "Yes" : "No"]]),
      panel("Drive readiness", evidence, check,
        el("p", { className: "quiet small" }, "Workspace enforcement is unverified. Review workspace policies and approvals separately.")),
      panel("Before a migration",
        line("Account identity", "Confirm the source, destination and available space.", "Accounts", "accounts"),
        line("Local rules", "Review restrictions and validate the installed pack.", "Policy Studio", "studio", { tab: "Policies" }),
        line("Agent access", "Preference · " + S.assistant + ". Gateway and tools unverified.", "Assistant settings", "settings", { tab: "assistant" }),
        line("Rule impact", "Explore with synthetic files in an isolated preview.", "Sample folders", "rehearsal"),
        line("Human review", "Check pending decisions before resuming.", "Approvals", "approvals"),
        line("Activity and evidence", "Review recorded calls and item outcomes.", "Audit log", "log")));
  },
};
