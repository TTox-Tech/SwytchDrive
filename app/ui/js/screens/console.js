// 0. Console. Agentic: the conversation fills the page under a status panel (spec, plan, move);
// a move request shows up in the chat with Approve and Deny. Manual: the 5-step spec wizard.
import { el, head, notice, button } from "../ui.js";
import { go } from "../app.js";
import { S } from "../state.js";
import { agenticMode, chatOn } from "../gateway.js";
import { mountChat } from "./assistant.js";
import { wizard, statusPanel } from "./specwizard.js";
import { t } from "../strings.js";

export default {
  get hint() { return t("console.hint"); },
  async render(main) {
    if (!chatOn()) {
      main.append(head(t("console.title"), null, t("console.manual")));
      return wizard(main);
    }
    const agentic = S.assistant === "hermes" && agenticMode();
    // Console exists only in Agentic mode (Manual has no chat). OpenClaw chats without tools.
    main.append(head(t("console.title"), null, t(agentic ? "console.agentic" : "console.chatOnly")));
    // A move that began and stopped part way: offer it here instead of taking over the window.
    const p = S.job?.progress;
    if (S.job?.resumable && !S.running && p?.total) main.append(notice(t("console.stopped", { pct: Math.floor((p.done / p.total) * 100) }), "",
      button(t("console.resume"), () => go("move"), { primary: true })));
    const box = el("section", { className: "console", ariaLabel: t("console.conversation") });
    main.append(statusPanel(), box);
    mountChat(box, { roomy: true });
  },
};
