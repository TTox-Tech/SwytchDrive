// Console, Agentic: the conversation, with the plan, Approve and the running move inside it. In
// Manual the shell opens the move page instead (see go() in app.js).
import { mountChat } from "./assistant.js";

export default { render: main => mountChat(main) };
