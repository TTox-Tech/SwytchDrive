// 0. Console: the conversation fills the page. A move request shows up in the chat with Approve and Deny.
import { el, chip, head } from "../ui.js";
import { S } from "../state.js";
import { agenticMode } from "../gateway.js";
import { mountChat } from "./assistant.js";

const NAMES = { hermes: "Hermes", openclaw: "OpenClaw" };

export default {
  hint: "Approve covers one exact plan. The policy pack still checks every call.",
  async render(main) {
    const name = NAMES[S.assistant];
    const agentic = S.assistant === "hermes" && agenticMode();
    main.append(head("Console",
      chip(agentic ? "info" : "quiet", agentic ? "Agentic" : name ? "Manual" : "No assistant"),
      agentic ? `${name} scans and drafts. Moves wait for your Approve.` : name ? `${name} answers and previews. You start every move.` : "Pick an assistant in Settings to chat here."));
    const box = el("section", { className: "console", ariaLabel: "Conversation" });
    main.append(box);
    mountChat(box, { roomy: true });
  },
};
