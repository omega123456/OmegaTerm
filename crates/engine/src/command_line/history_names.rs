use std::fmt::Write;

use crate::shells::remote::connection::Server;

pub const OF_THIS_COMPUTER: &str = "fish";
const DISTRIBUTION_PREFIX: &str = "wsl_";
const SERVER_PREFIX: &str = "ssh_";
const USUAL_PORT: &str = "22";
const PORT_SEPARATOR: char = ' ';
const CODE_START: char = '_';

pub fn of_distribution(name: &str) -> String {
    format!("{DISTRIBUTION_PREFIX}{}", with_codes(name))
}

pub fn of_server(server: &Server) -> String {
    let host = server.host.to_lowercase();
    if server.port == USUAL_PORT {
        return format!("{SERVER_PREFIX}{}", with_codes(&host));
    }
    let address = format!("{host}{PORT_SEPARATOR}{}", server.port);
    format!("{SERVER_PREFIX}{}", with_codes(&address))
}

fn with_codes(name: &str) -> String {
    name.bytes().fold(String::new(), |mut coded, byte| {
        let is_safe = byte.is_ascii_lowercase() || byte.is_ascii_digit();
        if is_safe {
            coded.push(char::from(byte));
            return coded;
        }
        let _ = write!(coded, "{CODE_START}{byte:02x}");
        coded
    })
}
