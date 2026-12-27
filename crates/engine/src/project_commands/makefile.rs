use std::collections::HashSet;

use makefile_lossless::{Makefile, Rule};

use crate::contract::project_commands::{SourceNotice, SourceNoticeKind};

use super::safety::{escape_control_characters, is_safe_command_name};

const INCLUDES_MESSAGE: &str = "It includes other files. Some commands may be missing.";
const COMPUTED_TARGETS_MESSAGE: &str =
    "Some targets are computed or pattern rules and are skipped.";
const PARSE_PROBLEMS_MESSAGE: &str = "Parts of this Makefile couldn't be read.";
const SPECIAL_TARGETS: [&str; 21] = [
    ".PHONY",
    ".SUFFIXES",
    ".DEFAULT",
    ".PRECIOUS",
    ".INTERMEDIATE",
    ".SECONDARY",
    ".SECONDEXPANSION",
    ".DELETE_ON_ERROR",
    ".IGNORE",
    ".LOW_RESOLUTION_TIME",
    ".SILENT",
    ".EXPORT_ALL_VARIABLES",
    ".NOTPARALLEL",
    ".ONESHELL",
    ".POSIX",
    ".MAKE",
    ".DEFAULT_GOAL",
    ".WAIT",
    ".EXTRA_PREREQS",
    ".RECIPEPREFIX",
    ".SHELLFLAGS",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MakefileTarget {
    pub name: String,
    pub is_safe_name: bool,
    pub definition: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParsedMakefile {
    pub targets: Vec<MakefileTarget>,
    pub notices: Vec<SourceNotice>,
}

pub fn parse_makefile(text: &str) -> ParsedMakefile {
    let parsed = Makefile::parse(text);
    let mut notices = Vec::new();
    if !parsed.errors().is_empty() {
        notices.push(SourceNotice {
            kind: SourceNoticeKind::Partial,
            message: PARSE_PROBLEMS_MESSAGE.into(),
        });
    }
    let tree = parsed.tree();
    if tree.includes().next().is_some() {
        notices.push(SourceNotice {
            kind: SourceNoticeKind::Partial,
            message: INCLUDES_MESSAGE.into(),
        });
    }
    let extracted = extract_targets(&tree);
    if extracted.skipped_computed {
        notices.push(SourceNotice {
            kind: SourceNoticeKind::Partial,
            message: COMPUTED_TARGETS_MESSAGE.into(),
        });
    }
    ParsedMakefile {
        targets: extracted.targets,
        notices,
    }
}

struct ExtractedTargets {
    targets: Vec<MakefileTarget>,
    skipped_computed: bool,
}

fn extract_targets(makefile: &Makefile) -> ExtractedTargets {
    let mut state = TargetCollector::default();
    for rule in makefile.rules() {
        state.collect_rule(&rule);
    }
    ExtractedTargets {
        targets: state.targets,
        skipped_computed: state.skipped_computed,
    }
}

#[derive(Default)]
struct TargetCollector {
    seen: HashSet<String>,
    targets: Vec<MakefileTarget>,
    skipped_computed: bool,
}

impl TargetCollector {
    fn collect_rule(&mut self, rule: &Rule) {
        let definition = recipe_summary(rule);
        for raw_target in rule.targets() {
            self.collect_target(raw_target.trim(), definition.as_ref());
        }
    }

    fn collect_target(&mut self, target: &str, definition: Option<&String>) {
        if target.is_empty() || is_special_target(target) {
            return;
        }
        if is_computed_or_pattern(target) {
            self.skipped_computed = true;
            return;
        }
        if !self.seen.insert(target.to_owned()) {
            return;
        }
        let is_safe_name = is_safe_command_name(target);
        self.targets.push(MakefileTarget {
            name: displayed_name(target, is_safe_name),
            is_safe_name,
            definition: definition.cloned(),
        });
    }
}

fn recipe_summary(rule: &Rule) -> Option<String> {
    let lines: Vec<String> = rule
        .recipes()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .map(|line| escape_control_characters(&line))
        .collect();
    (!lines.is_empty()).then(|| lines.join(" && "))
}

fn is_special_target(target: &str) -> bool {
    SPECIAL_TARGETS.contains(&target)
}

fn is_computed_or_pattern(target: &str) -> bool {
    target.contains('$')
        || target.contains('%')
        || target.contains('*')
        || target.contains('?')
        || target.contains('[')
}

fn displayed_name(name: &str, is_safe_name: bool) -> String {
    if is_safe_name {
        return name.to_owned();
    }
    escape_control_characters(name)
}
