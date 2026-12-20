// 0. Console. Agentic: the conversation fills the page under a status panel (spec, plan, move);
// a move request shows up in the chat with Approve and Deny. Manual: the 5-step spec wizard.
import { el, head, notice, button } from "../ui.js";
import { go } from "../app.js";
import { S } from "../state.js";
import { agenticMode, chatOn } from "../gateway.js";
import { mountChat } from "./assistant.js";
import { wizard, statusPanel } from "./specwizard.js";

export default {
  hint: "Approve covers one exact plan. The policy pack still checks every call.",
  async render(main) {
    if (!chatOn()) {
      main.append(head("Console", null, "Describe the move once: source, destination, scope and rules. The plan, Approve and the report all follow this spec."));
      return wizard(main);
    }
    const agentic = S.assistant === "hermes" && agenticMode();
    // Console exists only in Agentic mode (Manual has no chat). OpenClaw chats without tools.
    main.append(head("Console", null,
      agentic ? "The agent checks what is set up, asks for what is missing, scans and drafts. Moves wait for your Approve." : "The agent answers and proposes selections. You start every move."));
    // A move that began and stopped part way: offer it here instead of taking over the window.
    const p = S.job?.progress;
    if (S.job?.resumable && !S.running && p?.total) main.append(notice(`A move stopped part way · ${Math.floor((p.done / p.total) * 100)}% done.`, "",
      button("Resume on Move", () => go("move"), { primary: true })));
    const box = el("section", { className: "console", ariaLabel: "Conversation" });
    main.append(statusPanel(), box);
    mountChat(box, { roomy: true });
  },
};
