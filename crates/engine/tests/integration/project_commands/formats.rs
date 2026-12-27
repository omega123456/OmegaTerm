use std::fs;
use std::path::Path;

use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::{
    PackageManager, ProjectCommandSourceKind, ProjectCommandsAvailability, SourceNoticeKind,
    SourcePlacement,
};
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::project_commands::cargo_config::parse_cargo_config;
use omegaterm_engine::project_commands::justfile::parse_justfile;
use omegaterm_engine::project_commands::makefile::parse_makefile;
use omegaterm_engine::project_commands::package_json::parse_package_json;
use omegaterm_engine::project_commands::tools::KnownTools;
use omegaterm_engine::project_commands::{DiscoveryInput, DiscoveryLimits, discover};
use tempfile::TempDir;

fn discover_at(
    folder: &Path,
    home: &Path,
    shell: ShellId,
) -> omegaterm_engine::contract::project_commands::ProjectCommandsSnapshot {
    discover(&DiscoveryInput {
        pane: PaneId::unique(),
        shell,
        folder: folder.to_path_buf(),
        home: home.to_path_buf(),
        platform: Platform::current(),
        has_draft: false,
        unavailable: None,
        known_tools: KnownTools::unknown(),
        limits: DiscoveryLimits::default(),
    })
}

#[test]
fn package_json_preserves_order_detects_hooks_and_handles_mistakes() {
    let text = r#"{
        "packageManager": "pnpm@12.18.0",
        "scripts": {
            "zebra": "echo z",
            "pretest": "node reset.js",
            "test": "vitest run",
            "posttest": "node report.js",
            "alpha": "echo a",
            "bad-value": 42
        }
    }"#;
    let parsed = parse_package_json(text);

    assert_eq!(parsed.package_manager, Some(PackageManager::Pnpm));
    let names: Vec<&str> = parsed
        .scripts
        .iter()
        .map(|script| script.name.as_str())
        .collect();
    assert_eq!(names, ["zebra", "pretest", "test", "posttest", "alpha"]);
    let test_script = &parsed.scripts[2];
    assert_eq!(
        test_script
            .before_hook
            .as_ref()
            .map(|hook| hook.name.as_str()),
        Some("pretest")
    );
    assert_eq!(
        test_script
            .after_hook
            .as_ref()
            .map(|hook| hook.name.as_str()),
        Some("posttest")
    );
    assert_eq!(parsed.notices.len(), 1);
    assert_eq!(parsed.notices[0].kind, SourceNoticeKind::Partial);

    let broken = parse_package_json("{ secret_token_12345");
    assert_eq!(broken.notices.len(), 1);
    assert_eq!(broken.notices[0].kind, SourceNoticeKind::Unreadable);
    assert!(!broken.notices[0].message.contains("secret_token_12345"));

    let bad_scripts = parse_package_json(r#"{"scripts": ["not-an-object"]}"#);
    assert_eq!(bad_scripts.notices.len(), 1);
    assert_eq!(bad_scripts.notices[0].kind, SourceNoticeKind::Partial);
}

fn detected_manager(project: &Path, home: &Path) -> (PackageManager, Option<String>) {
    let snapshot = discover_at(project, home, ShellId::Zsh);
    let ProjectCommandsAvailability::Available(result) = snapshot.availability else {
        panic!("expected available");
    };
    let ProjectCommandSourceKind::PackageJson(manager) = result.sources[0].kind else {
        panic!("expected package.json");
    };
    (
        manager,
        result.sources[0].commands[0].insert_invocation.clone(),
    )
}

#[test]
fn package_manager_follows_package_manager_field_then_lock_file_then_npm() {
    let files = TempDir::new().unwrap();
    let home = files.path().join("home");
    fs::create_dir_all(&home).unwrap();

    for (lock_name, expected) in [
        ("pnpm-lock.yaml", PackageManager::Pnpm),
        ("yarn.lock", PackageManager::Yarn),
        ("bun.lock", PackageManager::Bun),
        ("bun.lockb", PackageManager::Bun),
        ("package-lock.json", PackageManager::Npm),
        ("npm-shrinkwrap.json", PackageManager::Npm),
    ] {
        let project = files.path().join(lock_name.replace('.', "_"));
        fs::create_dir_all(&project).unwrap();
        fs::write(
            project.join("package.json"),
            r#"{"scripts":{"dev":"vite"}}"#,
        )
        .unwrap();
        fs::write(project.join(lock_name), "").unwrap();
        let (manager, invocation) = detected_manager(&project, &home);
        assert_eq!(manager, expected);
        assert_eq!(invocation, Some(format!("{} run dev", expected.program())));
    }

    let fallback = files.path().join("fallback");
    fs::create_dir_all(&fallback).unwrap();
    fs::write(
        fallback.join("package.json"),
        r#"{"scripts":{"dev":"vite"}}"#,
    )
    .unwrap();
    assert_eq!(detected_manager(&fallback, &home).0, PackageManager::Npm);

    let declared = files.path().join("declared");
    fs::create_dir_all(&declared).unwrap();
    fs::write(
        declared.join("package.json"),
        r#"{"packageManager":"bun@1.4.0","scripts":{"dev":"vite"}}"#,
    )
    .unwrap();
    fs::write(declared.join("pnpm-lock.yaml"), "").unwrap();
    assert_eq!(detected_manager(&declared, &home).0, PackageManager::Bun);
}

#[test]
fn cargo_config_reads_string_and_array_aliases_and_skips_home_config() {
    let text = r#"
[alias]
dev = "run --package omegaterm-app"
test-all = ["nextest", "run", "--workspace"]
unsupported = 123
"#;
    let parsed = parse_cargo_config(text);
    let names: Vec<&str> = parsed
        .aliases
        .iter()
        .map(|alias| alias.name.as_str())
        .collect();
    assert_eq!(names, ["dev", "test-all"]);
    assert_eq!(
        parsed.aliases[0].definition,
        "cargo run --package omegaterm-app"
    );
    assert_eq!(parsed.aliases[1].body, "nextest run --workspace");
    assert_eq!(parsed.notices.len(), 1);
    assert_eq!(parsed.notices[0].kind, SourceNoticeKind::Partial);

    let broken = parse_cargo_config("[alias\nsecret_toml_body");
    assert_eq!(broken.notices.len(), 1);
    assert_eq!(broken.notices[0].kind, SourceNoticeKind::Unreadable);
    assert!(!broken.notices[0].message.contains("secret_toml_body"));

    let files = TempDir::new().unwrap();
    let home = files.path().join("home");
    fs::create_dir_all(home.join(".cargo")).unwrap();
    fs::write(
        home.join(".cargo/config.toml"),
        "[alias]\nhome-only = \"check\"\n",
    )
    .unwrap();
    let snapshot = discover_at(&home, &home, ShellId::Zsh);
    let ProjectCommandsAvailability::Available(result) = snapshot.availability else {
        panic!("expected available");
    };
    assert!(result.sources.is_empty());
}

#[test]
fn makefile_reads_literal_targets_skips_special_and_reports_includes_and_computed() {
    let text = "\
include other.mk
.PHONY: build clean
build:
\tcargo build
$(COMPUTED):
\techo nope
%.o: %.c
\tcc -c $<
clean:
\trm -rf target
build:
\techo duplicate
";
    let parsed = parse_makefile(text);
    let names: Vec<&str> = parsed
        .targets
        .iter()
        .map(|target| target.name.as_str())
        .collect();
    assert_eq!(names, ["build", "clean"]);
    assert_eq!(parsed.targets[0].definition.as_deref(), Some("cargo build"));
    assert!(
        parsed
            .notices
            .iter()
            .any(|notice| notice.message.contains("includes other files"))
    );
    assert!(
        parsed
            .notices
            .iter()
            .any(|notice| notice.message.contains("computed or pattern"))
    );
}

#[test]
fn justfile_reads_headers_descriptions_and_parameters_without_evaluating() {
    let text = "\
import 'other.just'
mod tools
set shell := ['bash', '-cu']
version := `echo never-run`

# Build the site
build:
    echo building

# Send to server
deploy target env='staging' *flags: build
    echo deploying

[doc(\"Run checks\")]
@check +files:
    echo checking

[private]
secret:
    echo hidden

_helper:
    echo hidden
";
    let parsed = parse_justfile(text);
    let names: Vec<&str> = parsed
        .recipes
        .iter()
        .map(|recipe| recipe.name.as_str())
        .collect();
    assert_eq!(names, ["build", "deploy", "check"]);
    assert_eq!(
        parsed.recipes[0].description.as_deref(),
        Some("Build the site")
    );
    assert!(parsed.recipes[0].required_arguments.is_empty());
    assert_eq!(parsed.recipes[1].required_arguments, vec!["target"]);
    assert_eq!(parsed.recipes[2].description.as_deref(), Some("Run checks"));
    assert_eq!(parsed.recipes[2].required_arguments, vec!["files"]);
    assert!(
        parsed
            .notices
            .iter()
            .any(|notice| notice.message.contains("imports other files"))
    );
    assert!(
        parsed
            .notices
            .iter()
            .any(|notice| notice.message.contains("modules"))
    );
}

#[test]
fn required_arguments_append_space_and_disable_new_pane_launch() {
    let files = TempDir::new().unwrap();
    let home = files.path().join("home");
    let project = files.path().join("site");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&project).unwrap();
    fs::write(
        project.join("justfile"),
        "# Deploy\ndeploy target:\n    echo hi\nbuild:\n    echo build\n",
    )
    .unwrap();
    let snapshot = discover_at(&project, &home, ShellId::Zsh);
    let ProjectCommandsAvailability::Available(result) = snapshot.availability else {
        panic!("expected available");
    };
    let deploy = &result.sources[0].commands[0];
    let build = &result.sources[0].commands[1];
    assert_eq!(deploy.insert_invocation.as_deref(), Some("just deploy "));
    assert_eq!(deploy.launch_invocation, None);
    assert_eq!(build.insert_invocation.as_deref(), Some("just build"));
    assert_eq!(build.launch_invocation.as_deref(), Some("just build"));
    assert_eq!(result.sources[0].placement, SourcePlacement::CurrentFolder);
}
