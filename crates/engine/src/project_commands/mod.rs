pub mod cargo_config;
pub mod justfile;
pub mod local_paths;
pub mod makefile;
pub mod package_json;
pub mod safety;
pub mod tools;
pub mod workspaces;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::contract::identifiers::PaneId;
use crate::contract::project_commands::{
    PackageManager, ProjectCommand, ProjectCommandSource, ProjectCommandSourceKind,
    ProjectCommandsAvailability, ProjectCommandsResult, ProjectCommandsSnapshot, SourceNotice,
    SourceNoticeKind, SourcePlacement, UnavailableReason,
};
use crate::contract::shells::{Platform, ShellId};
use crate::project::ProjectFacts;

use self::cargo_config::parse_cargo_config;
use self::justfile::parse_justfile;
use self::local_paths::{
    BoundedReadError, check_local_folder, is_home_cargo_folder, read_bounded_file,
    safe_regular_file,
};
use self::makefile::parse_makefile;
use self::package_json::{PackageManagerSearch, detect_package_manager, parse_package_json};
use self::safety::{InvocationInput, build_invocations};
use self::tools::KnownTools;
use self::workspaces::{WorkspaceSearch, discover_workspace_packages};

const PACKAGE_JSON_NAME: &str = "package.json";
const MAKEFILE_NAMES: [&str; 3] = ["Makefile", "makefile", "GNUmakefile"];
const JUSTFILE_NAMES: [&str; 4] = ["justfile", "Justfile", ".justfile", ".Justfile"];
const CARGO_DIR_NAME: &str = ".cargo";
const CARGO_CONFIG_NAME: &str = "config.toml";
const TOO_LARGE_MESSAGE: &str = "This file is too large to read here.";
const UNREADABLE_FILE_MESSAGE: &str = "This file can't be read.";
const RESULT_LIMIT_MESSAGE: &str = "Some commands were left out because this project has many.";
const TIME_LIMIT_MESSAGE: &str = "Reading stopped early because it took too long.";

#[derive(Clone, Copy, Debug)]
pub struct DiscoveryLimits {
    pub max_duration: Duration,
    pub max_file_bytes: u64,
    pub max_directories_visited: usize,
    pub max_workspace_packages: usize,
    pub max_commands_per_source: usize,
    pub max_total_commands: usize,
}

impl Default for DiscoveryLimits {
    fn default() -> Self {
        Self {
            max_duration: Duration::from_millis(750),
            max_file_bytes: 512 * 1024,
            max_directories_visited: 256,
            max_workspace_packages: 128,
            max_commands_per_source: 256,
            max_total_commands: 500,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DiscoveryInput {
    pub pane: PaneId,
    pub shell: ShellId,
    pub folder: PathBuf,
    pub home: PathBuf,
    pub platform: Platform,
    pub has_draft: bool,
    pub unavailable: Option<UnavailableReason>,
    pub known_tools: KnownTools,
    pub limits: DiscoveryLimits,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum SourceFamily {
    PackageJson,
    Makefile,
    Justfile,
    CargoConfig,
}

impl SourceFamily {
    const ALL: [Self; 4] = [
        Self::PackageJson,
        Self::Makefile,
        Self::Justfile,
        Self::CargoConfig,
    ];
}

struct CandidateFile {
    file: PathBuf,
    working_folder: PathBuf,
    family: SourceFamily,
    placement: SourcePlacement,
}

struct DiscoverySession<'session> {
    input: &'session DiscoveryInput,
    pane_folder: PathBuf,
    boundary: PathBuf,
    is_in_repository: bool,
    deadline: Instant,
    root_package_manager: Option<PackageManager>,
    root_workspace_patterns: Vec<String>,
    already_read: HashSet<PathBuf>,
    remaining_commands: usize,
    hit_result_limit: bool,
    hit_time_limit: bool,
    sources: Vec<ProjectCommandSource>,
    notices: Vec<SourceNotice>,
}

pub fn discover(input: &DiscoveryInput) -> ProjectCommandsSnapshot {
    if let Some(reason) = unavailable_before_disk(input) {
        return unavailable_snapshot(input, reason);
    }
    let pane_folder = match check_local_folder(&input.folder, input.platform) {
        Ok(folder) => folder,
        Err(reason) => return unavailable_snapshot(input, reason),
    };
    let boundary = boundary_folder(&pane_folder, &input.home, input.platform);
    let is_in_repository = boundary.is_in_repository;
    let boundary_path = boundary.folder;
    let mut session = DiscoverySession {
        input,
        pane_folder,
        boundary: boundary_path.clone(),
        is_in_repository,
        deadline: Instant::now() + input.limits.max_duration,
        root_package_manager: None,
        root_workspace_patterns: Vec::new(),
        already_read: HashSet::new(),
        remaining_commands: input.limits.max_total_commands,
        hit_result_limit: false,
        hit_time_limit: false,
        sources: Vec::new(),
        notices: Vec::new(),
    };
    session.read_all();
    ProjectCommandsSnapshot {
        pane: input.pane,
        shell: input.shell.clone(),
        folder: input.folder.clone(),
        project_root: boundary_path,
        has_draft: input.has_draft,
        availability: ProjectCommandsAvailability::Available(ProjectCommandsResult {
            sources: session.sources,
            notices: session.notices,
        }),
    }
}

fn unavailable_before_disk(input: &DiscoveryInput) -> Option<UnavailableReason> {
    if let Some(reason) = input.unavailable {
        return Some(reason);
    }
    if matches!(input.shell, ShellId::Wsl(_)) {
        return Some(UnavailableReason::Wsl);
    }
    None
}

fn unavailable_snapshot(
    input: &DiscoveryInput,
    reason: UnavailableReason,
) -> ProjectCommandsSnapshot {
    ProjectCommandsSnapshot {
        pane: input.pane,
        shell: input.shell.clone(),
        folder: input.folder.clone(),
        project_root: input.folder.clone(),
        has_draft: input.has_draft,
        availability: ProjectCommandsAvailability::Unavailable(reason),
    }
}

struct Boundary {
    folder: PathBuf,
    is_in_repository: bool,
}

fn boundary_folder(pane_folder: &Path, home: &Path, platform: Platform) -> Boundary {
    let facts = ProjectFacts::read_on(pane_folder, home, platform);
    let Some(repository) = facts.repository() else {
        return Boundary {
            folder: pane_folder.to_path_buf(),
            is_in_repository: false,
        };
    };
    let Ok(canonical_repo) = check_local_folder(repository, platform) else {
        return Boundary {
            folder: pane_folder.to_path_buf(),
            is_in_repository: false,
        };
    };
    if pane_folder.starts_with(&canonical_repo) {
        return Boundary {
            folder: canonical_repo,
            is_in_repository: true,
        };
    }
    Boundary {
        folder: pane_folder.to_path_buf(),
        is_in_repository: false,
    }
}

struct ReadCandidate<'text> {
    candidate: &'text CandidateFile,
    label: String,
    text: &'text str,
}

impl DiscoverySession<'_> {
    fn read_all(&mut self) {
        self.inspect_root_package_json();
        self.read_primary_candidates();
        if !self.hit_time_limit && self.remaining_commands > 0 {
            self.read_workspace_packages();
        }
        self.append_limit_notices();
    }

    fn read_primary_candidates(&mut self) {
        let _ = self
            .primary_candidates()
            .into_iter()
            .try_for_each(|candidate| self.read_primary_candidate(candidate));
    }

    fn read_primary_candidate(&mut self, candidate: CandidateFile) -> Result<(), ()> {
        if self.is_past_deadline() {
            return Err(());
        }
        self.read_candidate(candidate);
        Ok(())
    }

    fn is_past_deadline(&mut self) -> bool {
        let past = Instant::now() >= self.deadline;
        self.hit_time_limit |= past;
        past
    }

    fn append_limit_notices(&mut self) {
        if self.hit_result_limit {
            self.notices.push(SourceNotice {
                kind: SourceNoticeKind::Partial,
                message: RESULT_LIMIT_MESSAGE.into(),
            });
        }
        if self.hit_time_limit {
            self.notices.push(SourceNotice {
                kind: SourceNoticeKind::Partial,
                message: TIME_LIMIT_MESSAGE.into(),
            });
        }
    }

    fn inspect_root_package_json(&mut self) {
        let Some(root_pkg) =
            safe_regular_file(&self.boundary.join(PACKAGE_JSON_NAME), &self.boundary)
        else {
            return;
        };
        let Ok(text) = read_bounded_file(&root_pkg, self.input.limits.max_file_bytes) else {
            return;
        };
        let parsed = parse_package_json(&text);
        self.root_package_manager = parsed.package_manager;
        self.root_workspace_patterns = parsed.workspace_patterns;
        self.notices.extend(parsed.workspace_notices);
    }

    fn primary_candidates(&self) -> Vec<CandidateFile> {
        let mut collector = CandidateCollector::default();
        for folder in folders_from_current_to_boundary(&self.pane_folder, &self.boundary) {
            self.collect_nearest_in(&folder, &mut collector);
        }
        if self.is_in_repository && self.boundary != self.pane_folder {
            self.collect_root_extras(&mut collector);
        }
        collector.candidates
    }

    fn collect_nearest_in(&self, folder: &Path, collector: &mut CandidateCollector) {
        let placement = self.placement_of(folder);
        for family in SourceFamily::ALL {
            self.try_collect_nearest(
                NearestTarget {
                    folder,
                    family,
                    placement,
                },
                collector,
            );
        }
    }

    fn try_collect_nearest(&self, target: NearestTarget<'_>, collector: &mut CandidateCollector) {
        if collector.seen_families.contains(&target.family) {
            return;
        }
        let Some(file) = self.find_source_file(target.folder, target.family) else {
            return;
        };
        if collector.seen_files.insert(file.clone()) {
            collector.seen_families.insert(target.family);
            collector.candidates.push(CandidateFile {
                file,
                working_folder: target.folder.to_path_buf(),
                family: target.family,
                placement: target.placement,
            });
        }
    }

    fn collect_root_extras(&self, collector: &mut CandidateCollector) {
        for family in SourceFamily::ALL {
            self.try_collect_root_extra(family, collector);
        }
    }

    fn try_collect_root_extra(&self, family: SourceFamily, collector: &mut CandidateCollector) {
        let Some(file) = self.find_source_file(&self.boundary, family) else {
            return;
        };
        if collector.seen_files.insert(file.clone()) {
            collector.candidates.push(CandidateFile {
                file,
                working_folder: self.boundary.clone(),
                family,
                placement: SourcePlacement::RepositoryRoot,
            });
        }
    }

    fn placement_of(&self, folder: &Path) -> SourcePlacement {
        if folder == self.pane_folder {
            return SourcePlacement::CurrentFolder;
        }
        if self.is_in_repository && folder == self.boundary {
            return SourcePlacement::RepositoryRoot;
        }
        SourcePlacement::NearestAncestor
    }

    fn find_source_file(&self, folder: &Path, family: SourceFamily) -> Option<PathBuf> {
        match family {
            SourceFamily::PackageJson => {
                safe_regular_file(&folder.join(PACKAGE_JSON_NAME), &self.boundary)
            }
            SourceFamily::Makefile => find_first_named(folder, &MAKEFILE_NAMES, &self.boundary),
            SourceFamily::Justfile => find_first_named(folder, &JUSTFILE_NAMES, &self.boundary),
            SourceFamily::CargoConfig => self.find_cargo_config(folder),
        }
    }

    fn find_cargo_config(&self, folder: &Path) -> Option<PathBuf> {
        if is_home_cargo_folder(folder, &self.input.home) {
            return None;
        }
        safe_regular_file(
            &folder.join(CARGO_DIR_NAME).join(CARGO_CONFIG_NAME),
            &self.boundary,
        )
    }

    fn read_workspace_packages(&mut self) {
        let search = WorkspaceSearch {
            root: &self.boundary,
            package_json_patterns: &self.root_workspace_patterns,
            already_read: &self.already_read,
            max_file_bytes: self.input.limits.max_file_bytes,
            max_directories: self.input.limits.max_directories_visited,
            max_packages: self.input.limits.max_workspace_packages,
            deadline: self.deadline,
        };
        let found = discover_workspace_packages(&search);
        self.notices.extend(found.notices);
        let _ = found
            .folders
            .into_iter()
            .try_for_each(|folder| self.read_workspace_folder(folder));
    }

    fn read_workspace_folder(&mut self, folder: PathBuf) -> Result<(), ()> {
        if self.is_past_deadline() {
            return Err(());
        }
        if self.remaining_commands == 0 {
            self.hit_result_limit = true;
            return Err(());
        }
        if let Some(file) = safe_regular_file(&folder.join(PACKAGE_JSON_NAME), &self.boundary) {
            self.read_candidate(CandidateFile {
                file,
                working_folder: folder,
                family: SourceFamily::PackageJson,
                placement: SourcePlacement::WorkspacePackage,
            });
        }
        Ok(())
    }

    fn read_candidate(&mut self, candidate: CandidateFile) {
        if !self.already_read.insert(candidate.file.clone()) {
            return;
        }
        let label = source_label(&candidate.file, &self.boundary);
        let text = match read_bounded_file(&candidate.file, self.input.limits.max_file_bytes) {
            Ok(text) => text,
            Err(error) => {
                self.sources
                    .push(self.unreadable_source(UnreadableCandidate {
                        candidate: &candidate,
                        label,
                        error,
                    }));
                return;
            }
        };
        let read = ReadCandidate {
            candidate: &candidate,
            label,
            text: &text,
        };
        let source = match candidate.family {
            SourceFamily::PackageJson => self.build_package_json_source(read),
            SourceFamily::CargoConfig => self.build_cargo_source(read),
            SourceFamily::Makefile => self.build_makefile_source(read),
            SourceFamily::Justfile => self.build_justfile_source(read),
        };
        let has_content = !source.commands.is_empty() || !source.notices.is_empty();
        if has_content {
            self.sources.push(source);
        }
    }

    fn build_package_json_source(&mut self, read: ReadCandidate<'_>) -> ProjectCommandSource {
        let parsed = parse_package_json(read.text);
        let manager = detect_package_manager(&PackageManagerSearch {
            declared: parsed.package_manager,
            root_declared: self.root_package_manager,
            folder: &read.candidate.working_folder,
            boundary: &self.boundary,
        });
        let kind = ProjectCommandSourceKind::PackageJson(manager);
        let availability = self.input.known_tools.availability(kind.program());
        let allowed = self.take_command_slots(parsed.scripts.len());
        let commands = parsed
            .scripts
            .into_iter()
            .take(allowed)
            .map(|script| {
                let invocations = build_invocations(&InvocationInput {
                    name: &script.name,
                    is_safe_name: script.is_safe_name,
                    source_kind: kind,
                    source_file: &read.candidate.file,
                    working_folder: &read.candidate.working_folder,
                    pane_folder: &self.pane_folder,
                    shell: &self.input.shell,
                    has_required_arguments: false,
                });
                ProjectCommand {
                    name: script.name,
                    is_safe_name: script.is_safe_name,
                    source_file: read.candidate.file.clone(),
                    source_label: read.label.clone(),
                    working_folder: read.candidate.working_folder.clone(),
                    source_kind: kind,
                    placement: read.candidate.placement,
                    subtitle: Some(script.body.clone()),
                    definition: Some(script.body),
                    before_hook: script.before_hook,
                    after_hook: script.after_hook,
                    required_arguments: Vec::new(),
                    insert_invocation: invocations.insert_invocation,
                    insert_disabled_reason: invocations.insert_disabled_reason,
                    launch_invocation: invocations.launch_invocation,
                    tool_availability: availability,
                }
            })
            .collect();
        ProjectCommandSource {
            file: read.candidate.file.clone(),
            label: read.label,
            working_folder: read.candidate.working_folder.clone(),
            kind,
            placement: read.candidate.placement,
            notices: parsed.notices,
            commands,
        }
    }

    fn build_cargo_source(&mut self, read: ReadCandidate<'_>) -> ProjectCommandSource {
        let parsed = parse_cargo_config(read.text);
        let kind = ProjectCommandSourceKind::CargoConfig;
        let availability = self.input.known_tools.availability(kind.program());
        let allowed = self.take_command_slots(parsed.aliases.len());
        let commands = parsed
            .aliases
            .into_iter()
            .take(allowed)
            .map(|alias| {
                let invocations = build_invocations(&InvocationInput {
                    name: &alias.name,
                    is_safe_name: alias.is_safe_name,
                    source_kind: kind,
                    source_file: &read.candidate.file,
                    working_folder: &read.candidate.working_folder,
                    pane_folder: &self.pane_folder,
                    shell: &self.input.shell,
                    has_required_arguments: false,
                });
                ProjectCommand {
                    name: alias.name,
                    is_safe_name: alias.is_safe_name,
                    source_file: read.candidate.file.clone(),
                    source_label: read.label.clone(),
                    working_folder: read.candidate.working_folder.clone(),
                    source_kind: kind,
                    placement: read.candidate.placement,
                    subtitle: Some(alias.body),
                    definition: Some(alias.definition),
                    before_hook: None,
                    after_hook: None,
                    required_arguments: Vec::new(),
                    insert_invocation: invocations.insert_invocation,
                    insert_disabled_reason: invocations.insert_disabled_reason,
                    launch_invocation: invocations.launch_invocation,
                    tool_availability: availability,
                }
            })
            .collect();
        ProjectCommandSource {
            file: read.candidate.file.clone(),
            label: read.label,
            working_folder: read.candidate.working_folder.clone(),
            kind,
            placement: read.candidate.placement,
            notices: parsed.notices,
            commands,
        }
    }

    fn build_makefile_source(&mut self, read: ReadCandidate<'_>) -> ProjectCommandSource {
        let parsed = parse_makefile(read.text);
        let kind = ProjectCommandSourceKind::Makefile;
        let availability = self.input.known_tools.availability(kind.program());
        let allowed = self.take_command_slots(parsed.targets.len());
        let commands = parsed
            .targets
            .into_iter()
            .take(allowed)
            .map(|target| {
                let invocations = build_invocations(&InvocationInput {
                    name: &target.name,
                    is_safe_name: target.is_safe_name,
                    source_kind: kind,
                    source_file: &read.candidate.file,
                    working_folder: &read.candidate.working_folder,
                    pane_folder: &self.pane_folder,
                    shell: &self.input.shell,
                    has_required_arguments: false,
                });
                ProjectCommand {
                    name: target.name,
                    is_safe_name: target.is_safe_name,
                    source_file: read.candidate.file.clone(),
                    source_label: read.label.clone(),
                    working_folder: read.candidate.working_folder.clone(),
                    source_kind: kind,
                    placement: read.candidate.placement,
                    subtitle: target.definition.clone(),
                    definition: target.definition,
                    before_hook: None,
                    after_hook: None,
                    required_arguments: Vec::new(),
                    insert_invocation: invocations.insert_invocation,
                    insert_disabled_reason: invocations.insert_disabled_reason,
                    launch_invocation: invocations.launch_invocation,
                    tool_availability: availability,
                }
            })
            .collect();
        ProjectCommandSource {
            file: read.candidate.file.clone(),
            label: read.label,
            working_folder: read.candidate.working_folder.clone(),
            kind,
            placement: read.candidate.placement,
            notices: parsed.notices,
            commands,
        }
    }

    fn build_justfile_source(&mut self, read: ReadCandidate<'_>) -> ProjectCommandSource {
        let parsed = parse_justfile(read.text);
        let kind = ProjectCommandSourceKind::Justfile;
        let availability = self.input.known_tools.availability(kind.program());
        let allowed = self.take_command_slots(parsed.recipes.len());
        let commands = parsed
            .recipes
            .into_iter()
            .take(allowed)
            .map(|recipe| {
                let has_required_arguments = !recipe.required_arguments.is_empty();
                let invocations = build_invocations(&InvocationInput {
                    name: &recipe.name,
                    is_safe_name: recipe.is_safe_name,
                    source_kind: kind,
                    source_file: &read.candidate.file,
                    working_folder: &read.candidate.working_folder,
                    pane_folder: &self.pane_folder,
                    shell: &self.input.shell,
                    has_required_arguments,
                });
                ProjectCommand {
                    name: recipe.name,
                    is_safe_name: recipe.is_safe_name,
                    source_file: read.candidate.file.clone(),
                    source_label: read.label.clone(),
                    working_folder: read.candidate.working_folder.clone(),
                    source_kind: kind,
                    placement: read.candidate.placement,
                    subtitle: recipe.description.clone(),
                    definition: recipe.description,
                    before_hook: None,
                    after_hook: None,
                    required_arguments: recipe.required_arguments,
                    insert_invocation: invocations.insert_invocation,
                    insert_disabled_reason: invocations.insert_disabled_reason,
                    launch_invocation: invocations.launch_invocation,
                    tool_availability: availability,
                }
            })
            .collect();
        ProjectCommandSource {
            file: read.candidate.file.clone(),
            label: read.label,
            working_folder: read.candidate.working_folder.clone(),
            kind,
            placement: read.candidate.placement,
            notices: parsed.notices,
            commands,
        }
    }

    fn take_command_slots(&mut self, requested: usize) -> usize {
        let allowed = requested
            .min(self.input.limits.max_commands_per_source)
            .min(self.remaining_commands);
        if allowed < requested {
            self.hit_result_limit = true;
        }
        self.remaining_commands -= allowed;
        allowed
    }

    fn unreadable_source(&self, unreadable: UnreadableCandidate<'_>) -> ProjectCommandSource {
        let message = match unreadable.error {
            BoundedReadError::TooLarge => TOO_LARGE_MESSAGE,
            BoundedReadError::InvalidUtf8 | BoundedReadError::Unreadable => UNREADABLE_FILE_MESSAGE,
        };
        let kind = match unreadable.candidate.family {
            SourceFamily::PackageJson => ProjectCommandSourceKind::PackageJson(
                self.root_package_manager.unwrap_or(PackageManager::Npm),
            ),
            SourceFamily::Makefile => ProjectCommandSourceKind::Makefile,
            SourceFamily::Justfile => ProjectCommandSourceKind::Justfile,
            SourceFamily::CargoConfig => ProjectCommandSourceKind::CargoConfig,
        };
        ProjectCommandSource {
            file: unreadable.candidate.file.clone(),
            label: unreadable.label,
            working_folder: unreadable.candidate.working_folder.clone(),
            kind,
            placement: unreadable.candidate.placement,
            notices: vec![SourceNotice {
                kind: SourceNoticeKind::Unreadable,
                message: message.into(),
            }],
            commands: Vec::new(),
        }
    }
}

struct NearestTarget<'target> {
    folder: &'target Path,
    family: SourceFamily,
    placement: SourcePlacement,
}

struct UnreadableCandidate<'candidate> {
    candidate: &'candidate CandidateFile,
    label: String,
    error: BoundedReadError,
}

#[derive(Default)]
struct CandidateCollector {
    candidates: Vec<CandidateFile>,
    seen_families: HashSet<SourceFamily>,
    seen_files: HashSet<PathBuf>,
}

fn folders_from_current_to_boundary(current: &Path, boundary: &Path) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    let mut folder = current;
    loop {
        folders.push(folder.to_path_buf());
        if folder == boundary {
            break;
        }
        let Some(parent) = folder.parent() else {
            break;
        };
        folder = parent;
    }
    folders
}

fn find_first_named(folder: &Path, names: &[&str], boundary: &Path) -> Option<PathBuf> {
    names
        .iter()
        .find_map(|name| safe_regular_file(&folder.join(name), boundary))
}

fn source_label(file: &Path, boundary: &Path) -> String {
    let relative = file.strip_prefix(boundary).unwrap_or(file);
    let parts: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}
