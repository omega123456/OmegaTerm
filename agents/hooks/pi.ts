// Added by omegaTerm, so that it can continue this conversation after a restart.
// It runs: omegaterm report-conversation pi <conversation>
import { execFile } from "node:child_process";

const PROGRAM = {{program}};

let earlierReports = Promise.resolve();

function send(conversation) {
  return new Promise((done) => {
    execFile(PROGRAM, ["report-conversation", "pi", conversation], () => done());
  });
}

function report(conversation) {
  if (!process.env.OMEGATERM_CONVERSATIONS) return;
  earlierReports = earlierReports.then(() => send(conversation));
}

function hasMessages(ctx) {
  return ctx.sessionManager.getEntries().some((entry) => entry.type === "message");
}

export default function (pi) {
  pi.on("session_start", (_event, ctx) => {
    if (ctx.mode !== "tui") return;
    report(hasMessages(ctx) ? ctx.sessionManager.getSessionId() : "");
  });
  pi.on("agent_start", (_event, ctx) => {
    if (ctx.mode !== "tui") return;
    report(ctx.sessionManager.getSessionId());
  });
}
