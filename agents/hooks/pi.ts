// Added by omegaTerm, so that it can continue this conversation after a restart.
// It runs: omegaterm report-conversation pi <conversation>
import { execFile } from "node:child_process";

const PROGRAM = {{program}};

function report(conversation, folder) {
  if (!process.env.OMEGATERM_CONVERSATIONS) return;
  return new Promise((done) => {
    execFile(PROGRAM, ["report-conversation", "pi", conversation, folder], () => done());
  });
}

function hasMessages(ctx) {
  return ctx.sessionManager.getEntries().some((entry) => entry.type === "message");
}

export default function (pi) {
  pi.on("session_start", (_event, ctx) => {
    if (ctx.mode !== "tui") return;
    const conversation = hasMessages(ctx) ? ctx.sessionManager.getSessionId() : "";
    return report(conversation, ctx.cwd);
  });
  pi.on("agent_start", (_event, ctx) => {
    if (ctx.mode !== "tui") return;
    return report(ctx.sessionManager.getSessionId(), ctx.cwd);
  });
}
