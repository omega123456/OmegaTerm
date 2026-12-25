// Added by omegaTerm, so that it can continue this conversation after a restart.
// It runs: omegaterm report-conversation amp <conversation>
import { execFile } from "node:child_process";

const PROGRAM = {{program}};

export default function (amp) {
  amp.on("agent.start", (event) => {
    if (!process.env.OMEGATERM_CONVERSATIONS) return;
    execFile(PROGRAM, ["report-conversation", "amp", event.thread.id], () => {});
  });
}
