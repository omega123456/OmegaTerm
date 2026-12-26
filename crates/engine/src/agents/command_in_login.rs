use std::path::Path;

use super::command_words::CommandSyntax;

const KEPT_PRIVATE: &str = " ";
const MARKS_THAT_CMD_CHANGES: [char; 3] = ['"', '%', '!'];

pub(super) struct CommandInLogin<'command> {
    pub command: &'command str,
    pub variable: &'command str,
    pub folder: Option<&'command Path>,
}

impl CommandInLogin<'_> {
    pub fn written_for(&self, syntax: CommandSyntax) -> Option<String> {
        let folder = match self.folder {
            Some(folder) => Some(folder.to_str().filter(|folder| is_on_one_line(folder))?),
            None => None,
        };
        let written = match syntax {
            CommandSyntax::Posix => self.for_posix(folder),
            CommandSyntax::PowerShell => self.for_power_shell(folder),
            CommandSyntax::Cmd => self.for_cmd(folder)?,
        };
        Some(format!("{KEPT_PRIVATE}{written}"))
    }

    fn for_posix(&self, folder: Option<&str>) -> String {
        let Self {
            command, variable, ..
        } = self;
        folder.map_or_else(
            || format!("env -u {variable} {command}"),
            |folder| {
                let quoted = folder.replace('\'', r"'\''");
                format!("env {variable}='{quoted}' {command}")
            },
        )
    }

    fn for_power_shell(&self, folder: Option<&str>) -> String {
        let Self {
            command, variable, ..
        } = self;
        let value = folder.map_or_else(
            || "$null".into(),
            |folder| format!("'{}'", folder.replace('\'', "''")),
        );
        format!(
            "& {{ $before = $env:{variable}; try {{ $env:{variable} = {value}; {command} }} \
             finally {{ $env:{variable} = $before }} }}"
        )
    }

    fn for_cmd(&self, folder: Option<&str>) -> Option<String> {
        let Self {
            command, variable, ..
        } = self;
        let folder = folder.unwrap_or_default();
        let is_kept_as_written = !folder.contains(MARKS_THAT_CMD_CHANGES);
        is_kept_as_written.then(|| format!(r#"cmd /s /c "set "{variable}={folder}" & {command}""#))
    }
}

fn is_on_one_line(folder: &str) -> bool {
    !folder.contains(char::is_control)
}
