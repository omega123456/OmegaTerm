// Added by omegaTerm, so that it can continue this conversation after a restart.
// It runs: omegaterm report-conversation opencode <conversation>
import { execFile } from "node:child_process";

const PROGRAM = {{program}};
const TIME_BETWEEN_LOOKS = 500;

let earlierReports = Promise.resolve();

function send(conversation) {
  return new Promise((done) => {
    execFile(PROGRAM, ["report-conversation", "opencode", conversation], () => done());
  });
}

function report(conversation) {
  earlierReports = earlierReports.then(() => send(conversation));
}

function mainSession(id, sessionWith) {
  const parent = sessionWith(id)?.parentID;
  return parent ? mainSession(parent, sessionWith) : id;
}

function watch(shownSession, sessionWith) {
  if (!process.env.OMEGATERM_CONVERSATIONS) return () => {};
  let reported;
  const look = () => {
    const shown = shownSession();
    const conversation = shown ? mainSession(shown, sessionWith) : "";
    if (conversation === reported) return;
    reported = conversation;
    report(conversation);
  };
  look();
  const timer = setInterval(look, TIME_BETWEEN_LOOKS);
  return () => clearInterval(timer);
}

async function tui(api) {
  const stop = watch(
    () => (api.route.current?.name === "session" ? api.route.current.params?.sessionID : undefined),
    (id) => api.state.session.get(id),
  );
  api.lifecycle.onDispose(stop);
}

function setup(api) {
  return watch(
    () => {
      const route = api.ui.router.current();
      return route.type === "session" ? route.sessionID : undefined;
    },
    (id) => api.data.session.get(id),
  );
}

export default { id: "omegaterm.conversation", setup, tui };
