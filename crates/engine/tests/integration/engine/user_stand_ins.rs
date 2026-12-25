use std::fs::{self, DirEntry};
use std::ops::Deref;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::pane_tester::PaneTester;
use crate::scripts_to_run::write_program;

const PROGRAMS: &str = "programs";
const STAND_IN_FOR_ALL: &str = "stand-in-for-all";
const SYSTEM: &str = "system";
const USERS: &str = "users";
const SWITCHING: &str = "switching";
const CALLS: &str = "calls";
const START_FILES: [&str; 6] = [
    ".bash_profile",
    ".bashrc",
    ".profile",
    ".zprofile",
    ".zshrc",
    ".shrc",
];
const FOLDERS_OF_SYSTEM: [&str; 4] = ["/bin", "/usr/bin", "/usr/sbin", "/sbin"];
const HARMLESS_PROGRAMS: [&str; 37] = [
    "awk", "bash", "cat", "chmod", "cp", "csh", "cut", "dash", "env", "grep", "head", "id", "kill",
    "ksh", "ln", "locale", "ls", "mkdir", "mktemp", "mv", "od", "paste", "ps", "rm", "rmdir",
    "sed", "seq", "sh", "sleep", "stty", "tail", "tcsh", "touch", "tr", "uname", "wc", "zsh",
];
const START_FOLDER_PREFIX: &str = "/tmp/omegaterm-start.";
const NOTE_OF_START_FOLDER: &str = "start-folder";

const STAND_IN: &str = r#"#!/bin/sh
case ${0##*/} in
    id) echo "$USER" ;;
    *-program) echo "from $USER" ;;
    *) exec /usr/bin/python3 "${0%/*}/switching.py" "${0##*/}" "$@" ;;
esac
"#;

const SWITCHING_PROGRAM: &str = r#"import getopt, getpass, os, re, signal, sys

program, words = sys.argv[1], sys.argv[2:]
stand_in = os.path.dirname(os.path.abspath(sys.argv[0]))
home = os.path.dirname(stand_in)
signal.signal(signal.SIGINT, signal.SIG_DFL)
IS_ROOT = "STAND_IN_ROOT"
MOST_ATTEMPTS = 3


def path_of(name):
    return os.path.join(home, "switching", name)


def read(name):
    return open(path_of(name)).read().strip() if os.path.exists(path_of(name)) else ""


def note(happening, details):
    with open(path_of("calls"), "a") as calls:
        calls.write(f"{happening}: {' '.join(details)}\n")


def fail(explanation, status=1):
    print(explanation, file=sys.stderr, flush=True)
    sys.exit(status)


def ask_for_password(question, explanation):
    for _ in range(MOST_ATTEMPTS if program == "sudo" else 1):
        note("password", [program])
        if getpass.getpass(question) == read(f"password-of-{program}"):
            return
        print("Sorry, try again.", file=sys.stderr, flush=True)
    fail(explanation)


def home_of(user):
    return os.path.join(home, "users", user)


def shell_of(user):
    return open(os.path.join(home_of(user), "login-shell")).read()


def variables_of(user):
    own = home_of(user)
    folders = [os.path.join(own, "bin"), stand_in, os.path.join(home, "system")]
    return {
        "HOME": own, "USER": user, "SHELL": shell_of(user), "PATH": ":".join(folders),
        "TMPDIR": os.path.join(own, "tmp"), "TERM": os.environ.get("TERM", ""),
        "LANG": "en_US.UTF-8", IS_ROOT: "yes" if user == "root" else "",
    }


def follow(child):
    while True:
        _, status = os.waitpid(child, os.WUNTRACED)
        if not os.WIFSTOPPED(status):
            sys.exit(os.waitstatus_to_exitcode(status) % 256)
        os.kill(os.getpid(), signal.SIGSTOP)
        os.kill(child, signal.SIGCONT)


def run(shell, arguments, variables, folder=None, has_terminal=True):
    child = os.fork()
    if child:
        signal.signal(signal.SIGINT, signal.SIG_IGN)
        signal.signal(signal.SIGTSTP, signal.SIG_IGN)
        follow(child)
    if not has_terminal:
        os.setsid()
    if folder:
        os.chdir(folder)
    try:
        os.execvpe(shell, arguments, variables)
    except OSError:
        print(f"{program}: {shell}: command not found", file=sys.stderr)
        os._exit(1)


def as_sudo_writes_it(words):
    protected = [re.sub(r"([^A-Za-z0-9_$-])", r"\\\1", word) for word in words if word]
    return " ".join(protected)


def shell_with(shell, name, words):
    return [name, "-c", as_sudo_writes_it(words)] if words else [name]


class Sudo:
    def __init__(self):
        options, self.command = getopt.getopt(words, "nlvsikbeEHu:g:p:D:")
        self.options = dict(options)
        self.assigned = {}
        while self.command and "=" in self.command[0]:
            name, value = self.command.pop(0).split("=", 1)
            self.assigned[name] = value
        if self.assigned and self.command[:1] in (["-s"], ["-i"]):
            self.options[self.command.pop(0)] = ""
        self.user = self.options.get("-u", "root")

    def is_allowed(self, command):
        only = read("only-command")
        return not only or " ".join(command) == only

    def let_in(self):
        if not read("password-of-sudo") or os.environ.get(IS_ROOT):
            return
        if os.path.exists(path_of("remembered")):
            return
        if "-n" in self.options:
            fail("sudo: a password is required")
        question = self.options.get("-p", "[sudo] password for me: ")
        ask_for_password(question, "sudo: 3 incorrect password attempts")
        if read("remembers") != "no":
            open(path_of("remembered"), "w").close()

    def answer(self):
        note("asks", [program, *words])
        if "-E" in self.options or "-H" in self.options:
            fail("usage: sudo -v [-ABkNnS] [-g group] [-h host] [-p prompt] [-u user]")
        self.let_in()
        sys.exit(0 if not self.command or self.is_allowed(self.command) else 1)

    def start(self):
        note("runs", [program, *words])
        self.let_in()
        variables = {**self.variables(), **self.assigned}
        shell, arguments, folder = self.wanted_program(variables)
        if not self.is_allowed(arguments):
            note("refuses", arguments)
            fail(f"Sorry, user me is not allowed to execute '{' '.join(arguments)}'.")
        run(shell, arguments, variables, folder)

    def variables(self):
        variables = variables_of(self.user)
        keeps_home = "-E" in self.options or ("-s" in self.options and read("keeps-home"))
        if "-E" in self.options:
            variables = {**os.environ, **variables}
        if keeps_home and "-H" not in self.options:
            variables["HOME"] = os.environ["HOME"]
        return variables

    def wanted_program(self, variables):
        if "-i" in self.options:
            shell = variables["SHELL"]
            name = "-" + os.path.basename(shell)
            return shell, shell_with(shell, name, self.command), variables["HOME"]
        if "-s" in self.options:
            shell = os.environ["SHELL"]
            if read("keeps-home"):
                variables["SHELL"] = shell
            return shell, shell_with(shell, shell, self.command), None
        return self.command[0], self.command, None

    def act(self):
        if "-l" in self.options or "-v" in self.options:
            self.answer()
        self.start()


class Su:
    def __init__(self):
        self.form = read("form-of-su")
        long_options = ["help", "login", "shell="]
        if self.form == "session-command":
            long_options.append("session-command=")
        plain_words = [word for word in words if word != "-"]
        parse = getopt.gnu_getopt if self.form == "session-command" else getopt.getopt
        options, rest = parse(plain_words, "lmps:c:", long_options)
        self.options = dict(options)
        self.is_login = "-" in words or "-l" in self.options or "--login" in self.options
        self.user = rest[0] if rest else "root"
        self.words_for_shell = rest[1:]

    def explain(self):
        print("Usage: su [options] [-] [user [argument...]]\n -c, --command <command>")
        if self.form == "session-command":
            print(" --session-command <command>")
        sys.exit(0 if self.form == "session-command" else 1)

    def words_with_command(self):
        for option in ("-c", "--session-command"):
            if option in self.options:
                return ["-c", self.options[option]]
        return self.words_for_shell

    def act(self):
        if "--help" in self.options:
            note("asks", [program, *words])
            self.explain()
        note("runs", [program, *words])
        if read("password-of-su") and not os.environ.get(IS_ROOT):
            ask_for_password("Password: ", "su: Authentication failure")
        variables = variables_of(self.user)
        shell = self.options.get("-s", self.options.get("--shell", variables["SHELL"]))
        variables["SHELL"] = shell
        name = "-" + os.path.basename(shell) if self.is_login else shell
        folder = variables["HOME"] if self.is_login else None
        arguments = [name, *self.words_with_command()]
        has_terminal = self.form != "takes-terminal" or len(arguments) == 1
        run(shell, arguments, variables, folder, has_terminal)


{"sudo": Sudo, "su": Su}[program]().act()
"#;

pub struct User<'user> {
    pub name: &'user str,
    pub login_shell: &'user str,
}

pub fn safe_path(home: &Path, own_home: &Path) -> String {
    let folders = [own_home.join("bin"), home.join(PROGRAMS), home.join(SYSTEM)];
    let folders = folders.map(|folder| folder.display().to_string());
    folders.join(":")
}

pub fn link_harmless_programs(home: &Path) {
    let system = home.join(SYSTEM);
    fs::create_dir_all(&system).unwrap();
    for name in HARMLESS_PROGRAMS {
        let places = FOLDERS_OF_SYSTEM.map(|folder| Path::new(folder).join(name));
        if let Some(program) = places.iter().find(|program| program.is_file()) {
            symlink(program, system.join(name)).unwrap();
        }
    }
}

pub fn write_start_files(home: &Path, own_home: &Path, more: &str) {
    let path = safe_path(home, own_home);
    for file in START_FILES {
        let text = format!("export PATH='{path}'\nloaded=\"$loaded {file}\"\n{more}\n");
        fs::write(own_home.join(file), text).unwrap();
    }
}

pub fn install(home: &Path) {
    link_harmless_programs(home);
    let programs = home.join(PROGRAMS);
    for folder in [&programs, &home.join(SWITCHING), &home.join("bin")] {
        fs::create_dir_all(folder).unwrap();
    }
    write_program(&programs.join(STAND_IN_FOR_ALL), STAND_IN);
    for program in ["sudo", "su"] {
        symlink(STAND_IN_FOR_ALL, programs.join(program)).unwrap();
    }
    fs::write(programs.join("switching.py"), SWITCHING_PROGRAM).unwrap();
    choose(home, "form-of-su", "session-command");
}

pub fn choose(home: &Path, name: &str, value: &str) {
    fs::write(home.join(SWITCHING).join(name), value).unwrap();
}

pub fn home_of(home: &Path, user: &str) -> PathBuf {
    home.join(USERS).join(user)
}

pub fn add_user(home: &Path, user: &User<'_>) {
    let own_home = home_of(home, user.name);
    for folder in ["bin", "tmp", "some folder"] {
        fs::create_dir_all(own_home.join(folder)).unwrap();
    }
    fs::write(own_home.join("login-shell"), user.login_shell).unwrap();
    fs::write(own_home.join("some file"), "").unwrap();
    let name = user.name;
    let stand_in = home.join(PROGRAMS).join(STAND_IN_FOR_ALL);
    for program in ["id".into(), format!("{name}-program")] {
        symlink(&stand_in, own_home.join("bin").join(program)).unwrap();
    }
    let alias = format!("alias {name}-alias='echo from {name}'");
    write_start_files(home, &own_home, &alias);
}

pub fn calls(tester: &PaneTester, happening: &str) -> Vec<String> {
    let calls = fs::read_to_string(tester.home.join(SWITCHING).join(CALLS)).unwrap_or_default();
    let start = format!("{happening}: ");
    let wanted = calls.lines().filter_map(|call| call.strip_prefix(&start));
    wanted.map(Into::into).collect()
}

pub fn private_folders_of(tester: &PaneTester, user: &str) -> usize {
    let folder = home_of(&tester.home, user).join("tmp");
    fs::read_dir(folder).unwrap().count()
}

fn start_folders_in(calls: &str) -> Vec<PathBuf> {
    let words = calls.split_whitespace();
    let files = words.filter(|word| word.starts_with(START_FOLDER_PREFIX));
    let mut folders: Vec<PathBuf> = files
        .map(|file| Path::new(file).parent().unwrap().into())
        .collect();
    folders.dedup();
    folders
}

pub fn start_folders(tester: &PaneTester) -> Vec<PathBuf> {
    start_folders_in(&calls(tester, "runs").join("\n"))
}

pub struct TidyTester(pub PaneTester);

impl Deref for TidyTester {
    type Target = PaneTester;

    fn deref(&self) -> &PaneTester {
        &self.0
    }
}

pub fn noted_start_folders(tester: &PaneTester) -> Vec<PathBuf> {
    folders_noted_in(&tester.home)
}

fn folders_noted_in(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.flat_map(|entry| folders_noted_at(&entry)).collect()
}

fn folders_noted_at(entry: &DirEntry) -> Vec<PathBuf> {
    if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
        return folders_noted_in(&entry.path());
    }
    if entry.file_name() != NOTE_OF_START_FOLDER {
        return Vec::new();
    }
    let note = fs::read_to_string(entry.path()).unwrap_or_default();
    if !note.starts_with(START_FOLDER_PREFIX) {
        return Vec::new();
    }
    vec![note.trim_end().into()]
}

impl Drop for TidyTester {
    fn drop(&mut self) {
        let calls = fs::read_to_string(self.home.join(SWITCHING).join(CALLS)).unwrap_or_default();
        let mut folders = start_folders_in(&calls);
        folders.extend(noted_start_folders(self));
        for folder in folders {
            let _ = fs::remove_dir_all(folder);
        }
    }
}
