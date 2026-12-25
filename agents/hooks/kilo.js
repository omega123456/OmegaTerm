// Added by omegaTerm, so that it can continue this conversation after a restart.
// It runs: omegaterm report-conversation kilo <conversation>
import { execFile } from "node:child_process";

const PROGRAM = {{program}};

async function belongsToSubagent(client, id) {
  const session = await client.session.get({ path: { id } }).catch(() => undefined);
  return Boolean(session?.data?.parentID);
}

export const OmegaTermConversation = async ({ client }) => ({
  "chat.message": async ({ sessionID }) => {
    if (!process.env.OMEGATERM_CONVERSATIONS) return;
    if (await belongsToSubagent(client, sessionID)) return;
    execFile(PROGRAM, ["report-conversation", "kilo", sessionID], () => {});
  },
});
