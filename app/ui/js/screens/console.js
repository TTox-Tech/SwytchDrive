// 0. Console: the conversation fills the page. A move request shows up in the chat with Approve and Deny.
import { el, chip, head, notice, button } from "../ui.js";
import { go } from "../app.js";
import { S } from "../state.js";
import { agenticMode } from "../gateway.js";
import { mountChat } from "./assistant.js";

const NAMES = { hermes: "Hermes", openclaw: "OpenClaw" };

export default {
  hint: "Approve covers one exact plan. The policy pack still checks every call.",
  async render(main) {
    const name = NAMES[S.assistant];
    const agentic = S.assistant === "hermes" && agenticMode();
    // Console exists only in Agentic mode (Manual has no chat). OpenClaw chats without tools.
    main.append(head("Console",
      chip("info", "Agentic"),
      agentic ? `${name} checks what is set up, asks for what is missing, scans and drafts. Moves wait for your Approve.` : `${name} answers and proposes selections. You start every move.`));
    // A move that began and stopped part way: offer it here instead of taking over the window.
    const p = S.job?.progress;
    if (S.job?.resumable && !S.running && p?.total) main.append(notice(`A move stopped part way · ${Math.floor((p.done / p.total) * 100)}% done.`, "",
      button("Resume on Move", () => go("move"), { primary: true })));
    const box = el("section", { className: "console", ariaLabel: "Conversation" });
    main.append(box);
    mountChat(box, { roomy: true });
  },
};
