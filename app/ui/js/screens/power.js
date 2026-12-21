// Session activity is separate from the durable, encrypted audit journal.
import { el, button, chip, head, activity, quiet } from "../ui.js";
import { go } from "../app.js";

const commands = new Map([
  ["swy whoami", "Check access"],
  ["swy policy validate", "Validate policies"],
  ["swytchdrive status source", "Storage A"],
  ["swytchdrive status dest", "Storage B"],
  ["swytchdrive scan", "Count items in A"],
]);
const history = [];
let pending = false;

function consoleView() {
  const input = el("input", { ariaLabel: "Console command", autocomplete: "off", spellcheck: false, placeholder: "swy whoami", maxLength: 80 });
  const output = el("div", { id: "transcript", role: "log", ariaLabel: "Console results" });
  const status = el("p", { role: "status", className: "small" });
  const run = button("Run", async () => {
    const command = input.value.trim();
    if (!commands.has(command)) { status.textContent = "Choose a command from the gallery. Shell input is disabled."; return; }
    if (pending) return;
    pending = true;
    paintConsole();
    try {
      history.unshift([command, await quiet("console", { input: command })]);
    } catch (error) {
      history.unshift([command, String(error).startsWith("Another task is running") ? "Another task is running. Wait for it to finish." : "Command failed. Check access, local policies and connectivity."]);
    } finally {
      history.length = Math.min(30, history.length);
      pending = false;
      paintConsole();
    }
  }, { primary: true });
  input.onkeydown = ev => { if (ev.key === "Enter") run.click(); };
  const select = command => { input.value = command; input.focus(); };
  output.paint = () => {
    run.disabled = pending;
    status.textContent = pending ? "Running…" : "";
    output.replaceChildren(...history.map(([cmd, result]) => el("div", {},
      button(cmd, () => select(cmd), { flat: true, title: "Load command" }), el("span", {}, result))));
  };
  output.paint();
  return el("section", { className: "box content" },
    el("h2", {}, "Console"),
    el("small", {}, "Read-only gallery · Select or type a command, then Run. Storage and scan use your Swytchcode quota."),
    el("div", { className: "actions" }, ...Array.from(commands, ([cmd, label]) => button(label, () => select(cmd), { title: cmd }))),
    el("div", { className: "inline" }, input, run), status, output);
}
function paintConsole() { document.querySelector("#transcript")?.paint(); }

export default {
  hint: "Activity stays in memory until reload. Audit log retains governed calls.",
  render(main) {
    const stream = el("div", { id: "activity", role: "log", ariaLabel: "App activity", tabIndex: 0 });
    let paused = false;
    const paint = () => {
      if (!stream.isConnected || paused) return;
      stream.replaceChildren(...activity.slice().reverse().map(([time, operation, outcome]) =>
        el("div", {}, el("time", {}, time), el("span", {}, operation),
          el("span", { className: outcome === "Failed" ? "bad" : "quiet" }, outcome))));
    };
    const pause = button("Pause view", () => {
      paused = !paused;
      pause.textContent = paused ? "Resume view" : "Pause view";
      paint();
    });
    main.append(head("Power Play", chip("ok", "Local session"), null,
      button("Audit log", () => go("log"))),
      consoleView(),
      el("section", { className: "box" },
        el("div", { className: "boxhead" }, el("h2", {}, "App activity"), el("small", {}, "Last 200 events · newest first"), pause), stream));
    stream.onactivity = paint;
    paint();
  },
};
