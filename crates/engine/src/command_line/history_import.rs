use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use thiserror::Error;

use super::fish_files::write_private;

const MOST_ENTRIES: usize = 10_000;
const COMMAND_START: &str = "- cmd: ";
const TIME_START: &str = "  when: ";
const OWN_HISTORY_FILE: &str = "fish/fish_history";
const FISH_HISTORY: &str = ".local/share/fish/fish_history";
const ZSH_HISTORY: &str = ".zsh_history";
const POWERSHELL_HISTORIES: [&str; 2] = [
    "AppData/Roaming/Microsoft/Windows/PowerShell/PSReadLine/ConsoleHost_history.txt",
    ".local/share/powershell/PSReadLine/ConsoleHost_history.txt",
];
const ZSH_SHIFTED_BYTE_MARK: u8 = 0x83;
const ZSH_BYTE_SHIFT: u8 = 0x20;
const ZSH_LINE_CONTINUES: char = '\\';
const POWERSHELL_LINE_CONTINUES: char = '`';

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoryEntry {
    pub command: String,
    pub when: u64,
}

#[derive(Debug, Error)]
pub enum HistoryNotImported {
    #[error("omegaTerm's history could not be read: {0}")]
    OwnHistoryUnreadable(io::Error),
    #[error("omegaTerm's history could not be saved: {0}")]
    NotSaved(io::Error),
}

pub struct HistoryPlaces {
    pub home: PathBuf,
    pub fish_data: PathBuf,
}

pub fn import(places: &HistoryPlaces) -> Result<usize, HistoryNotImported> {
    let entries = newest_entries(&places.home);
    let own_file = places.fish_data.join(OWN_HISTORY_FILE);
    let own_history = match fs::read_to_string(&own_file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(HistoryNotImported::OwnHistoryUnreadable(error));
        }
        found => found.unwrap_or_default(),
    };
    let imported: String = entries.iter().map(fish_record).collect();
    save(&own_file, &format!("{imported}{own_history}")).map_err(HistoryNotImported::NotSaved)?;
    Ok(entries.len())
}

fn save(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new_file = file.with_extension("new");
    write_private(&new_file, text)?;
    fs::rename(new_file, file)
}

fn newest_entries(home: &Path) -> Vec<HistoryEntry> {
    let mut entries = read_history(&home.join(FISH_HISTORY), fish_entries);
    entries.extend(read_history(&home.join(ZSH_HISTORY), zsh_entries));
    for file in POWERSHELL_HISTORIES {
        entries.extend(read_history(&home.join(file), powershell_entries));
    }
    entries.retain(|entry| is_wanted(&entry.command));
    entries.sort_by_key(|entry| entry.when);
    entries.split_off(entries.len().saturating_sub(MOST_ENTRIES))
}

fn is_wanted(command: &str) -> bool {
    !command.starts_with(' ') && !command.trim().is_empty()
}

type HistoryReader = fn(&HistoryFile) -> Vec<HistoryEntry>;

pub struct HistoryFile {
    pub bytes: Vec<u8>,
    pub last_change: u64,
}

fn read_history(file: &Path, read: HistoryReader) -> Vec<HistoryEntry> {
    let Ok(bytes) = fs::read(file) else {
        return Vec::new();
    };
    let last_change = fs::metadata(file)
        .and_then(|details| details.modified())
        .map_or(0, seconds_since_1970);
    read(&HistoryFile { bytes, last_change })
}

fn seconds_since_1970(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}

pub fn fish_entries(file: &HistoryFile) -> Vec<HistoryEntry> {
    let text = String::from_utf8_lossy(&file.bytes);
    let mut entries: Vec<HistoryEntry> = Vec::new();
    for line in text.lines() {
        if let Some(command) = line.strip_prefix(COMMAND_START) {
            entries.push(HistoryEntry {
                command: without_fish_escapes(command),
                when: 0,
            });
        }
        let time = line
            .strip_prefix(TIME_START)
            .and_then(|time| time.trim().parse().ok());
        if let Some(entry) = entries.last_mut() {
            entry.when = time.unwrap_or(entry.when);
        }
    }
    entries
}

fn without_fish_escapes(command: &str) -> String {
    let mut text = String::with_capacity(command.len());
    let mut characters = command.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match characters.next() {
            Some('n') => text.push('\n'),
            Some('\\') | None => text.push('\\'),
            Some(other) => text.extend(['\\', other]),
        }
    }
    text
}

fn fish_record(entry: &HistoryEntry) -> String {
    let command = entry.command.replace('\\', "\\\\").replace('\n', "\\n");
    format!("{COMMAND_START}{command}\n{TIME_START}{}\n", entry.when)
}

pub fn zsh_entries(file: &HistoryFile) -> Vec<HistoryEntry> {
    let text = String::from_utf8_lossy(&without_zsh_shifts(&file.bytes)).into_owned();
    let commands = joined_lines(&text, ZSH_LINE_CONTINUES);
    let count = commands.len();
    commands
        .into_iter()
        .enumerate()
        .map(|(position, line)| {
            let when = guessed_time(file.last_change, count - position);
            zsh_entry(&line, when)
        })
        .collect()
}

fn zsh_entry(line: &str, guessed_time: u64) -> HistoryEntry {
    let details = line
        .strip_prefix(": ")
        .and_then(|details| details.split_once(';'));
    let time = details.and_then(|(times, _)| times.split(':').next()?.trim().parse().ok());
    let command = details
        .filter(|_| time.is_some())
        .map(|(_, command)| command);
    HistoryEntry {
        command: command.unwrap_or(line).into(),
        when: time.unwrap_or(guessed_time),
    }
}

fn without_zsh_shifts(bytes: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(bytes.len());
    let mut bytes = bytes.iter().copied();
    while let Some(byte) = bytes.next() {
        if byte != ZSH_SHIFTED_BYTE_MARK {
            text.push(byte);
            continue;
        }
        text.extend(bytes.next().map(|shifted| shifted ^ ZSH_BYTE_SHIFT));
    }
    text
}

pub fn powershell_entries(file: &HistoryFile) -> Vec<HistoryEntry> {
    let text = String::from_utf8_lossy(&file.bytes).replace("\r\n", "\n");
    let commands = joined_lines(&text, POWERSHELL_LINE_CONTINUES);
    let count = commands.len();
    commands
        .into_iter()
        .enumerate()
        .map(|(position, command)| HistoryEntry {
            command,
            when: guessed_time(file.last_change, count - position),
        })
        .collect()
}

fn guessed_time(last_change: u64, commands_from_here: usize) -> u64 {
    let seconds_earlier = u64::try_from(commands_from_here).unwrap_or(u64::MAX);
    last_change.saturating_sub(seconds_earlier)
}

fn joined_lines(text: &str, continuation: char) -> Vec<String> {
    let mut commands = Vec::new();
    let mut unfinished = String::new();
    for line in text.lines() {
        if let Some(start) = line.strip_suffix(continuation) {
            unfinished.push_str(start);
            unfinished.push('\n');
            continue;
        }
        unfinished.push_str(line);
        commands.push(std::mem::take(&mut unfinished));
    }
    commands
}
