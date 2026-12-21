// Console. Agentic: the conversation, with the plan, Approve and the running move inside it.
// Manual: the 5-step spec wizard.
import { head } from "../ui.js";
import { chatOn } from "../gateway.js";
import { mountChat } from "./assistant.js";
import { wizard } from "./specwizard.js";
import { t } from "../strings.js";

export default {
  async render(main) {
    if (chatOn()) return mountChat(main);
    main.append(head(t("console.title"), null, t("console.manual")));
    return wizard(main);
  },
};
