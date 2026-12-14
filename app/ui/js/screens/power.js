// Session activity is separate from the durable, encrypted audit journal.
import { el, button, chip, head, activity } from "../ui.js";
import { go } from "../app.js";

export default {
  hint: "Activity stays in memory until reload. Audit log retains governed calls.",
  render(main) {
    const stream = el("div", { id: "activity", role: "log", ariaLabel: "App activity" });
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
      el("section", { className: "box" },
        el("div", { className: "boxhead" }, el("h2", {}, "App activity"), el("small", {}, "Last 200 events · newest first"), pause), stream));
    stream.onactivity = paint;
    paint();
  },
};
