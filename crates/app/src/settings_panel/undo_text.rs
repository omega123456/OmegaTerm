use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourChanges;
use omegaterm_engine::contract::layout::{ColourOwner, OwnColours};
use omegaterm_engine::contract::settings::{
    ColourChange, SettingChange, SettingName, Settings, ShortcutChange, ShortcutKeys, UndoStep,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::application::state::Application;

use super::setting_texts::{name_of, value_text};

const OTHER_CHANGE: &str = "the last change";

pub(super) fn undo_text(application: &Application) -> Option<String> {
    let taken_back = match application.next_undo()? {
        UndoStep::Settings(before) => changed_settings(before, application),
        UndoStep::OwnColours(before) => changed_own_colours(before, application),
    };
    Some(format!("Undo: {}", summary(&taken_back)))
}

fn summary(changes: &[String]) -> String {
    match changes {
        [] => OTHER_CHANGE.into(),
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        [first, others @ ..] => format!("{first} and {} more", others.len()),
    }
}

fn changed_settings(before: &Settings, application: &Application) -> Vec<String> {
    let now = application.settings();
    let platform = application.platform();
    let names = SettingName::ALL.iter().filter_map(|name| {
        let value = now.change_to_value_of(*name, platform);
        let is_changed = value != before.change_to_value_of(*name, platform);
        is_changed.then(|| format!("{} {}", name_of(*name), value_text(&value)))
    });
    names
        .chain(changed_colours(&before.colors, &now.colors))
        .chain(changed_shortcuts(before, now))
        .collect()
}

fn changed_own_colours(before: &OwnColours, application: &Application) -> Vec<String> {
    let owner = match before.owner {
        ColourOwner::Group(_) => "one group",
        ColourOwner::Tab(_) => "one tab",
    };
    let now = application
        .workspace()
        .own_colours(before.owner)
        .map(|own| own.colours)
        .unwrap_or_default();
    let changed = changed_colours(&before.colours, &now);
    match changed {
        Some(changed) => vec![format!("{changed} in {owner}")],
        None => vec![format!("the colours of {owner}")],
    }
}

fn changed_colours(before: &ColourChanges, now: &ColourChanges) -> Option<String> {
    let changed: Vec<ColourChange> = ColourRole::ALL
        .iter()
        .filter(|role| before.get(role) != now.get(role))
        .map(|role| ColourChange {
            role: *role,
            colour: now.get(role).copied(),
        })
        .collect();
    match changed[..] {
        [] => None,
        [only] => {
            let value = value_text(&SettingChange::Colour(only));
            Some(format!("colour \"{}\" {value}", only.role.label()))
        }
        _ => Some(format!("{} colours", changed.len())),
    }
}

fn changed_shortcuts(before: &Settings, now: &Settings) -> Option<String> {
    let shortcuts_before = all_shortcuts(before);
    let changed: Vec<ShortcutChange> = all_shortcuts(now)
        .into_iter()
        .filter(|shortcut| !shortcuts_before.contains(shortcut))
        .collect();
    match changed[..] {
        [] => None,
        [only] => {
            let value = value_text(&SettingChange::Shortcut(only));
            Some(format!("shortcut \"{}\" {value}", only.action.label()))
        }
        _ => Some(format!("{} shortcuts", changed.len())),
    }
}

fn all_shortcuts(settings: &Settings) -> Vec<ShortcutChange> {
    [Platform::Mac, Platform::Windows]
        .into_iter()
        .flat_map(|platform| shortcuts_on(platform, settings))
        .collect()
}

pub(super) fn shortcuts_on(platform: Platform, settings: &Settings) -> Vec<ShortcutChange> {
    let changes = &settings.shortcuts[platform];
    ShortcutAction::ALL
        .iter()
        .filter(|action| !action.is_retired())
        .map(|action| ShortcutChange {
            platform,
            action: *action,
            keys: changes.get(action).map_or(ShortcutKeys::Default, |keys| {
                keys.map_or(ShortcutKeys::Removed, ShortcutKeys::Changed)
            }),
        })
        .collect()
}
