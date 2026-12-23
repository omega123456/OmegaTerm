use crate::contract::activity::ExitStatus;
use crate::contract::remote::ServerName;
use crate::shells::secret::is_secret;
use crate::terminal::messages::Message;

const LOST: ExitStatus = ExitStatus(255);
const STOPPED_ON_MACOS: ExitStatus = ExitStatus(146);
const STOPPED_ON_LINUX: ExitStatus = ExitStatus(148);
const HIGHEST_STATUS_OF_A_PROGRAM: ExitStatus = ExitStatus(128);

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
        [STOPPED_ON_MACOS, STOPPED_ON_LINUX].contains(&self.status)
    }

    pub fn may_be_a_refused_script(&self) -> bool {
        (1..=HIGHEST_STATUS_OF_A_PROGRAM.0).contains(&self.status.0)
    }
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
