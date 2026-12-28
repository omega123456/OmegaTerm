use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::NamedKey;

use super::pane_tester::PaneTester;
use crate::scripts_to_run::write_program;

const PROGRAMS: &str = "programs";
const SERVERS: &str = "servers";
const CONNECTIONS: &str = "connections";
const LOGIN_SHELL: &str = "login-shell";
const PASSWORD: &str = "password";
const START_FILES: [&str; 3] = [".bash_profile", ".zshrc", ".profile"];
pub const ROUTER: &str = "router";

const SSH: &str = r#"#!/bin/sh
stand_in=${0%/*}
port=22 user=$(id -un) asks= has_terminal=
while getopts Gtp:l:o:J:i: option; do
    case $option in
        G) asks=yes ;;
        t) has_terminal=yes ;;
        p) port=$OPTARG ;;
        l) user=$OPTARG ;;
        o | J | i) ;;
        *) exit 255 ;;
    esac
done
shift $((OPTIND - 1))
destination=$1
shift
case $destination in *@*) user=${destination%@*} ;; esac
host=${destination##*@}
if [ -n "$asks" ]; then
    printf '%s\n' "user $user" "hostname $host.example" "port $port" 'requesttty auto' \
        'sessiontype default' 'stdinnull no' 'forkafterauthentication no'
    exit
fi
exec /usr/bin/python3 "$stand_in/connection.py" "$host" "$user" "$*"
"#;

const CONNECTION: &str = r#"import fcntl, getpass, os, pty, select, signal, sys, termios, tty

host, user, command = sys.argv[1:]
stand_in = os.path.dirname(os.path.abspath(__file__))
home = os.path.join(os.path.dirname(stand_in), "servers", host)
SUSPEND = b"\x1a"
ENTER = b"\r"
ESCAPE_KEY = b"~"
LOST = 255


def read(name):
    path = os.path.join(home, name)
    return open(path).read().strip() if os.path.exists(path) else ""


def note(name, content, mode="ab"):
    with open(os.path.join(home, name), mode) as notes:
        notes.write(content)


def note_connection():
    kind = "with the script" if command else "plainly"
    with open(os.path.join(stand_in, "..", "connections"), "a") as connections:
        connections.write(f"{host} {kind}\n")
    note("connection-id", str(os.getpid()).encode(), "wb")
    note("started-with", repr([sys.argv, dict(os.environ)]).encode(), "wb")


def leave_when_interrupted(*_):
    os._exit(LOST)


def log_in():
    if read("refuses"):
        print(f"ssh: connect to host {host}: Connection refused", flush=True)
        os._exit(LOST)
    if read("notices-an-interrupt"):
        signal.signal(signal.SIGINT, leave_when_interrupted)
    wanted = read("password")
    while wanted and getpass.getpass(f"{user}@{host}'s password: ") != wanted:
        print("Permission denied, please try again.", flush=True)


def start_shell():
    shell = read("login-shell")
    variables = {
        "HOME": home, "SHELL": shell, "USER": user, "LANG": "en_US.UTF-8",
        "TERM": os.environ["TERM"], "TMPDIR": os.path.join(home, "tmp"),
        "PATH": f"{home}/bin:{stand_in}:/usr/bin:/bin",
    }
    arguments = [shell, "-c", command] if command else ["-" + os.path.basename(shell)]
    os.chdir(home)
    os.execve(shell, arguments, variables)


def pass_on_size(*_):
    size = fcntl.ioctl(0, termios.TIOCGWINSZ, b"\0" * 8)
    fcntl.ioctl(terminal, termios.TIOCSWINSZ, size)


def leave(status, words):
    termios.tcsetattr(0, termios.TCSADRAIN, usual_mode)
    print(words, flush=True)
    os._exit(status)


def lose_connection(*_):
    os.close(terminal)
    leave(LOST, "client_loop: send disconnect: Broken pipe")


def suspend():
    termios.tcsetattr(0, termios.TCSADRAIN, usual_mode)
    print("[suspend ssh]", flush=True)
    os.kill(os.getpid(), signal.SIGTSTP)
    tty.setraw(0, termios.TCSADRAIN)


def pass_on(keys):
    global waiting_keys
    note("typed", keys)
    waiting_keys += keys


def send_waiting_keys():
    global waiting_keys
    waiting_keys = waiting_keys[os.write(terminal, waiting_keys):]


def ends_with_an_escape(keys):
    return keys.endswith(ENTER + ESCAPE_KEY) or (is_line_start and keys == ESCAPE_KEY)


def is_suspending(keys, position):
    is_after_enter = keys[:position].endswith(ENTER) or (position == 0 and is_line_start)
    return is_after_enter and keys[position:position + 2] == ESCAPE_KEY + SUSPEND


def pass_on_keys():
    global is_line_start
    keys = os.read(0, 4096)
    if not keys:
        os._exit(LOST)
    if ends_with_an_escape(keys):
        keys += os.read(0, 1)
    position = keys.find(ESCAPE_KEY + SUSPEND)
    if position >= 0 and is_suspending(keys, position):
        pass_on(keys[:position])
        send_waiting_keys()
        suspend()
        keys = keys[position + 2:]
    pass_on(keys)
    is_line_start = keys.endswith(ENTER) or not keys


def read_output():
    try:
        return os.read(terminal, 65536)
    except OSError:
        return b""


def pass_on_output():
    output = read_output()
    while output:
        output = output[os.write(1, output):]
        if not output:
            return True
    return False


note_connection()
log_in()
usual_mode = termios.tcgetattr(0)
shell, terminal = pty.fork()
if shell == 0:
    start_shell()
signal.signal(signal.SIGWINCH, pass_on_size)
signal.signal(signal.SIGUSR1, lose_connection)
tty.setraw(0, termios.TCSADRAIN)
pass_on_size()
os.set_blocking(terminal, False)
waiting_keys = b""
is_line_start = True
is_open = True
while is_open:
    ready, writable, _ = select.select([0, terminal], [terminal] if waiting_keys else [], [])
    if writable:
        send_waiting_keys()
    if 0 in ready and read("ends-before-reading"):
        leave(LOST, "client_loop: send disconnect: Broken pipe")
    if 0 in ready:
        pass_on_keys()
    if terminal in ready:
        is_open = pass_on_output()
status = os.waitstatus_to_exitcode(os.waitpid(shell, 0)[1])
leave(status % 256, f"Connection to {host} closed.")
"#;

const ROUTER_SHELL: &str = r#"#!/bin/sh
if [ "$1" = -c ]; then
    echo '% Unknown command'
    exit 1
fi
while printf 'router> ' && read -r line; do
    [ "$line" != exit ] || exit 0
    echo "the router did $line"
done
"#;

pub struct Server<'server> {
    pub name: &'server str,
    pub login_shell: &'server str,
    pub password: &'server str,
}

impl<'server> Server<'server> {
    pub const fn with_shell(name: &'server str, login_shell: &'server str) -> Self {
        Self {
            name,
            login_shell,
            password: "",
        }
    }
}

pub fn write_start_files(home: &Path, stand_in: &Path, more: &str) {
    let text = format!(
        "export PATH='{}':'{}':/usr/bin:/bin\n{more}\n",
        stand_in.display(),
        home.join("bin").display()
    );
    for file in START_FILES {
        fs::write(home.join(file), &text).unwrap();
    }
}

pub fn install(home: &Path) {
    let stand_in = home.join(PROGRAMS);
    fs::create_dir_all(&stand_in).unwrap();
    write_program(&stand_in.join("ssh"), SSH);
    fs::write(stand_in.join("connection.py"), CONNECTION).unwrap();
    write_start_files(home, &stand_in, "alias near-alias='echo from here'");
}

pub fn server_home(home: &Path, name: &str) -> PathBuf {
    home.join(SERVERS).join(name)
}

pub fn add_server(home: &Path, server: &Server<'_>) {
    let own_home = server_home(home, server.name);
    for folder in ["bin", "tmp", "some folder"] {
        fs::create_dir_all(own_home.join(folder)).unwrap();
    }
    fs::write(own_home.join(LOGIN_SHELL), server.login_shell).unwrap();
    fs::write(own_home.join(PASSWORD), server.password).unwrap();
    fs::write(own_home.join("some file"), "").unwrap();
    let program = format!("{}-program", server.name);
    write_program(&own_home.join("bin").join(program), "#!/bin/sh\necho far\n");
    let more = format!("alias {0}-alias='echo from {0}'", server.name);
    write_start_files(&own_home, &home.join(PROGRAMS), &more);
}

pub fn add_router(home: &Path) {
    let own_home = server_home(home, ROUTER);
    fs::create_dir_all(own_home.join("tmp")).unwrap();
    let shell = own_home.join("router-shell");
    write_program(&shell, ROUTER_SHELL);
    fs::write(own_home.join(LOGIN_SHELL), shell.to_str().unwrap()).unwrap();
}

pub fn name_the_account(home: &Path, server: &str, account: &str) {
    let script = format!("#!/bin/sh\necho {account}\n");
    let programs = server_home(home, server).join("bin");
    write_program(&programs.join("id"), &script);
}

pub fn cut_connection(tester: &PaneTester, server: &str) {
    let connection = note_of(tester, server, "connection-id");
    let cut = Command::new("/bin/kill")
        .args(["-USR1", &connection])
        .status();
    assert!(cut.unwrap().success());
}

pub fn note_of(tester: &PaneTester, server: &str, name: &str) -> String {
    let note = fs::read(server_home(&tester.home, server).join(name)).unwrap();
    String::from_utf8_lossy(&note).into_owned()
}

pub fn connections(tester: &PaneTester) -> Vec<String> {
    let connections = fs::read_to_string(tester.home.join(CONNECTIONS)).unwrap_or_default();
    connections.lines().map(Into::into).collect()
}

pub fn private_folders_on(tester: &PaneTester, server: &str) -> usize {
    let folder = server_home(&tester.home, server).join("tmp");
    fs::read_dir(folder).unwrap().count()
}

pub fn latest_server(tester: &PaneTester) -> Option<String> {
    let events = tester.pane_events().into_iter().rev();
    let mut changes = events.filter_map(|event| match event {
        PaneEvent::ServerChanged(server) => Some(server),
        _ => None,
    });
    changes.next().flatten().map(|server| server.to_string())
}

pub fn wait_for_server(tester: &PaneTester, server: Option<&str>) {
    tester.wait_until(&format!("the pane is on {server:?}"), |tester| {
        latest_server(tester).as_deref() == server && tester.snapshot().command_line.is_some()
    });
}

pub fn suspend_ssh(tester: &PaneTester) {
    tester.press_named(NamedKey::Enter);
    tester.ask_text("~");
    tester.press_control('z');
}
