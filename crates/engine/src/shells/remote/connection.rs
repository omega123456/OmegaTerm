use std::ffi::OsStr;

use crate::contract::activity::ExitStatus;
use crate::contract::remote::ServerName;
use crate::project::readable;
use crate::shells::remote::repeating::AnnouncedLogin;
use crate::shells::secret::is_secret;
use crate::terminal::messages::Message;

const LOST: ExitStatus = ExitStatus(255);
const REFUSED_BY_SUDO_OR_SU: ExitStatus = ExitStatus(1);
const HIGHEST_STATUS_OF_A_PROGRAM: ExitStatus = ExitStatus(128);
const STOPPED_BY_SUSPEND_ON_MACOS: ExitStatus = ExitStatus(145);
const STOPPED_BY_KEY_ON_MACOS: ExitStatus = ExitStatus(146);
const STOPPED_BY_SUSPEND_ON_LINUX: ExitStatus = ExitStatus(147);
const STOPPED_BY_KEY_ON_LINUX: ExitStatus = ExitStatus(148);
const STOPPED: [ExitStatus; 4] = [
    STOPPED_BY_SUSPEND_ON_MACOS,
    STOPPED_BY_KEY_ON_MACOS,
    STOPPED_BY_SUSPEND_ON_LINUX,
    STOPPED_BY_KEY_ON_LINUX,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Server {
    pub name: ServerName,
    pub host: String,
    pub port: String,
    pub user: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StartedConnection {
    pub number: String,
    pub server: Server,
}

impl StartedConnection {
    pub fn read(message: &Message) -> Option<Self> {
        let mut values = message.values().into_iter();
        Some(Self {
            number: values.next().filter(|number| is_secret(number))?,
            server: Server {
                name: ServerName::new(&values.next()?),
                host: values.next()?,
                port: values.next()?,
                user: values.next()?,
            },
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FurtherShell {
    OnServer(Server),
    OfOtherUser(String),
}

impl FurtherShell {
    pub const fn is_of_other_user(&self) -> bool {
        matches!(self, Self::OfOtherUser(_))
    }

    pub fn was_lost(&self, ended: &EndedConnection) -> bool {
        !self.is_of_other_user() && ended.was_lost()
    }

    pub fn may_have_refused_the_script(&self, ended: &EndedConnection) -> bool {
        let was_refused_by_itself =
            self.is_of_other_user() && ended.status == REFUSED_BY_SUDO_OR_SU;
        ended.may_be_a_refused_script() && !was_refused_by_itself
    }

    pub fn expects_an_answer_after(&self, ended: &EndedConnection) -> bool {
        !self.is_of_other_user() || self.may_have_refused_the_script(ended)
    }

    pub fn explanation_after_a_refused_script(&self) -> String {
        match self {
            Self::OnServer(server) => format!(
                "{} can't run omegaTerm's command line. Connecting again without it. \
                 You may have to log in again.",
                server.name
            ),
            Self::OfOtherUser(user) => format!(
                "{} can't run omegaTerm's command line. Starting the shell again without it. \
                 You may have to type the password again.",
                readable(OsStr::new(user))
            ),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnnouncedShell {
    pub number: String,
    pub shell: FurtherShell,
    pub login: Option<AnnouncedLogin>,
}

impl AnnouncedShell {
    pub fn on_server(message: &Message) -> Option<Self> {
        let started = StartedConnection::read(message)?;
        Some(Self {
            number: started.number,
            shell: FurtherShell::OnServer(started.server),
            login: AnnouncedLogin::read(message),
        })
    }

    pub fn of_other_user(message: &Message) -> Option<Self> {
        let mut values = message.values().into_iter();
        Some(Self {
            number: values.next().filter(|number| is_secret(number))?,
            shell: FurtherShell::OfOtherUser(values.next()?),
            login: None,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EndedConnection {
    pub number: String,
    pub status: ExitStatus,
}

impl EndedConnection {
    pub fn read(message: &Message) -> Option<Self> {
        let mut values = message.values().into_iter();
        Some(Self {
            number: values.next()?,
            status: ExitStatus(values.next()?.parse().ok()?),
        })
    }

    pub fn was_lost(&self) -> bool {
        self.status == LOST
    }

    pub fn is_suspended(&self) -> bool {
        is_stopped(self.status)
    }

    pub fn may_be_a_refused_script(&self) -> bool {
        (1..=HIGHEST_STATUS_OF_A_PROGRAM.0).contains(&self.status.0)
    }
}

pub fn is_stopped(status: ExitStatus) -> bool {
    STOPPED.contains(&status)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AfterConnection {
    pub ended: EndedConnection,
    pub connects_again: bool,
    pub line: Option<String>,
}

impl AfterConnection {
    pub const fn without_a_line(ended: EndedConnection) -> Self {
        Self {
            ended,
            connects_again: false,
            line: None,
        }
    }
}
