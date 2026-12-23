use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign::KeyPair;
use omegaterm_engine::agents::rule_updates::{
    DownloadError, InstalledRules, PublishedRules, Publisher, RuleSource, RuleUpdateError,
    RuleUpdates, SignatureError, SignedFile, SigningKey, read_limited,
};
use omegaterm_engine::agents::rules::{RuleFolders, RuleLibrary, ScreenReading};
use omegaterm_engine::contract::agents::{AgentId, ScreenFacts};
use omegaterm_engine::contract::settings::TerminalSettings;
use omegaterm_engine::folders::PersonalFolders;
use tempfile::TempDir;

use super::stage::{built_in_catalogue, screen_text};

const A_DAY: Duration = Duration::from_hours(24);
const A_MINUTE: Duration = Duration::from_mins(1);
const MORE_THAN_A_DOWNLOAD_MAY_HAVE: usize = 2_000_001;
const PACKAGER_KEY: &str = include_str!("packager_signature/test-key.pub");
const PACKAGER_BUNDLE: &[u8] = include_bytes!("packager_signature/agent-rules.json");
const PACKAGER_SIGNATURE: &str = include_str!("packager_signature/agent-rules.json.sig");

struct Signer {
    keys: KeyPair,
}

impl Signer {
    fn new() -> Self {
        Self {
            keys: KeyPair::generate_unencrypted_keypair().unwrap(),
        }
    }

    fn public_key(&self) -> SigningKey {
        let text = self.keys.pk.to_box().unwrap().into_string();
        SigningKey::from_packager_text(&STANDARD.encode(text)).unwrap()
    }

    fn sign(&self, contents: &[u8]) -> SignedFile {
        let signature = minisign::sign(Some(&self.keys.pk), &self.keys.sk, contents, None, None);
        SignedFile {
            contents: contents.to_vec(),
            signature: STANDARD.encode(signature.unwrap().into_string()),
        }
    }
}

#[derive(Clone, Default)]
struct ScriptedServer {
    published: Arc<Mutex<Option<SignedFile>>>,
    downloads: Arc<AtomicUsize>,
}

impl RuleSource for ScriptedServer {
    fn download(&self) -> Result<SignedFile, DownloadError> {
        self.downloads.fetch_add(1, Ordering::Relaxed);
        let published = self.published.lock().unwrap().clone();
        published.ok_or_else(|| io::Error::other("the server is away").into())
    }
}

struct Installation {
    updates: RuleUpdates,
    server: ScriptedServer,
    signer: Signer,
    settings: TerminalSettings,
    folders: PersonalFolders,
    now: SystemTime,
    _home: TempDir,
}

impl Installation {
    fn new() -> Self {
        let signer = Signer::new();
        let key = signer.public_key();
        Self::trusting(key, signer)
    }

    fn trusting(key: SigningKey, signer: Signer) -> Self {
        let home = TempDir::new().unwrap();
        let folders = PersonalFolders::in_home(home.path());
        folders.create().unwrap();
        let server = ScriptedServer::default();
        let publisher = Publisher {
            key,
            source: Box::new(server.clone()),
        };
        Self {
            updates: RuleUpdates::new(Arc::new(built_in_catalogue()), &folders, publisher),
            server,
            signer,
            settings: TerminalSettings::default(),
            folders,
            now: SystemTime::now(),
            _home: home,
        }
    }

    fn publish(&self, signed: SignedFile) {
        *self.server.published.lock().unwrap() = Some(signed);
    }

    fn publish_files(&self, files: &[(&str, &str)]) {
        self.publish(self.signer.sign(&bundle(files)));
    }

    fn check(&self) -> Result<InstalledRules, RuleUpdateError> {
        self.updates.install_if_due(&self.settings, self.now)
    }

    fn check_a_day_later(&mut self) -> Result<InstalledRules, RuleUpdateError> {
        self.now += A_DAY;
        self.check()
    }

    fn downloads(&self) -> usize {
        self.server.downloads.load(Ordering::Relaxed)
    }

    fn library(&self) -> RuleLibrary {
        let folders = RuleFolders {
            built_in: "missing".into(),
            downloaded: self.folders.downloaded_agent_rules(),
            own: self.folders.own_agent_rules(),
        };
        RuleLibrary::load(&built_in_catalogue(), &folders)
    }

    fn claude_answer(&self) -> Option<ScreenReading> {
        let facts = ScreenFacts {
            live_bottom: screen_text("anything"),
            ..ScreenFacts::default()
        };
        let library = self.library();
        let rules = library.rules_for(&claude())?;
        Some(rules.read(&facts))
    }
}

#[cfg(unix)]
pub fn publisher_of(files: &[(&str, &str)]) -> Publisher {
    let signer = Signer::new();
    let server = ScriptedServer::default();
    *server.published.lock().unwrap() = Some(signer.sign(&bundle(files)));
    Publisher {
        key: signer.public_key(),
        source: Box::new(server),
    }
}

fn claude() -> AgentId {
    AgentId("claude".into())
}

fn bundle(files: &[(&str, &str)]) -> Vec<u8> {
    let files: BTreeMap<&str, &str> = files.iter().copied().collect();
    serde_json::to_vec(&BTreeMap::from([("files", files)])).unwrap()
}

fn claude_rules(version: &str, state: &str) -> String {
    format!(
        "id = 'claude'\nversion = '{version}'\n[[rules]]\nid = 'any'\nstate = '{state}'\ncontains = ['anything']"
    )
}

#[test]
fn signed_rules_are_installed_and_used() {
    let installation = Installation::new();
    installation.publish_files(&[("claude.toml", &claude_rules("2026.2", "blocked"))]);

    let installed = installation.check().unwrap();
    assert_eq!(installed.agents, [claude()]);
    assert_eq!(installed.problems, []);
    assert_eq!(installation.claude_answer(), Some(ScreenReading::NeedsYou));
}

#[test]
fn rules_with_a_wrong_signature_are_refused_and_the_rules_before_stay() {
    let mut installation = Installation::new();
    installation.publish_files(&[("claude.toml", &claude_rules("2026.2", "blocked"))]);
    installation.check().unwrap();

    let newer_bundle = bundle(&[("claude.toml", &claude_rules("2026.3", "idle"))]);
    installation.publish(Signer::new().sign(&newer_bundle));
    let refusal = installation.check_a_day_later().unwrap_err();

    assert!(matches!(
        refusal,
        RuleUpdateError::NotSigned(SignatureError::Refused(_))
    ));
    assert_eq!(installation.claude_answer(), Some(ScreenReading::NeedsYou));
}

#[test]
fn rules_changed_after_signing_are_refused() {
    let installation = Installation::new();
    let mut signed = installation
        .signer
        .sign(&bundle(&[("claude.toml", &claude_rules("2026.2", "idle"))]));
    signed.contents.push(b' ');
    installation.publish(signed);

    assert!(matches!(
        installation.check(),
        Err(RuleUpdateError::NotSigned(_))
    ));
    assert_eq!(installation.claude_answer(), None);
}

#[test]
fn a_signature_that_cannot_be_read_is_refused() {
    let installation = Installation::new();
    for signature in ["not base64!", "////", "bm90IGEgc2lnbmF0dXJl"] {
        installation.publish(SignedFile {
            contents: bundle(&[]),
            signature: signature.into(),
        });
        fs::remove_dir_all(installation.folders.downloaded_agent_rules()).unwrap();
        installation.folders.create().unwrap();

        assert!(matches!(
            installation.check(),
            Err(RuleUpdateError::NotSigned(_))
        ));
    }
}

#[test]
fn a_signed_bundle_that_is_broken_is_refused() {
    let installation = Installation::new();
    installation.publish(installation.signer.sign(b"{\"files\": "));

    assert!(matches!(
        installation.check(),
        Err(RuleUpdateError::Unreadable(_))
    ));
}

#[test]
fn broken_files_and_files_for_a_newer_engine_are_refused_one_by_one() {
    let mut installation = Installation::new();
    installation.publish_files(&[("claude.toml", &claude_rules("2026.2", "blocked"))]);
    installation.check().unwrap();

    let for_newer_engine = format!("min_engine_version = 4\n{}", claude_rules("2026.3", "idle"));
    let codex_rules = claude_rules("2026.1", "working").replace("claude", "codex");
    installation.publish_files(&[
        ("claude.toml", &for_newer_engine),
        ("codex.toml", &codex_rules),
        ("gemini.toml", "id = 'gemini"),
    ]);
    let installed = installation.check_a_day_later().unwrap();
    let refused_files: Vec<&str> = installed
        .problems
        .iter()
        .map(|problem| problem.file.as_str())
        .collect();

    assert_eq!(installed.agents, [AgentId("codex".into())]);
    assert_eq!(refused_files, ["claude.toml", "gemini.toml"]);
    assert_eq!(installation.claude_answer(), Some(ScreenReading::NeedsYou));
}

#[test]
fn only_newer_rules_replace_downloaded_ones() {
    let mut installation = Installation::new();
    installation.publish_files(&[("claude.toml", &claude_rules("2026.10", "blocked"))]);
    installation.check().unwrap();

    installation.publish_files(&[("claude.toml", &claude_rules("2026.9", "idle"))]);
    let installed = installation.check_a_day_later().unwrap();
    assert_eq!(installed, InstalledRules::default());
    assert_eq!(installation.claude_answer(), Some(ScreenReading::NeedsYou));

    installation.publish_files(&[("claude.toml", &claude_rules("2026.11", "working"))]);
    installation.check_a_day_later().unwrap();
    assert_eq!(installation.claude_answer(), Some(ScreenReading::Working));
}

#[test]
fn the_name_of_a_published_file_never_decides_where_it_is_saved() {
    let installation = Installation::new();
    let rules = claude_rules("2026.2", "blocked");
    let for_nobody = rules.replace("claude", "../../nobody");
    installation.publish_files(&[
        ("../../../escaped.toml", &rules),
        ("nobody.toml", &for_nobody),
    ]);

    assert_eq!(installation.check().unwrap().agents, [claude()]);
    let mut saved: Vec<String> = fs::read_dir(installation.folders.downloaded_agent_rules())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    saved.sort();
    assert_eq!(saved, ["claude.toml", "last-check"]);
}

#[test]
fn rules_are_downloaded_once_a_day() {
    let mut installation = Installation::new();
    installation.publish_files(&[]);
    installation.check().unwrap();
    installation.now += A_DAY - A_MINUTE;
    installation.check().unwrap();
    assert_eq!(installation.downloads(), 1);

    installation.now += A_MINUTE;
    installation.check().unwrap();
    assert_eq!(installation.downloads(), 2);
}

#[test]
fn a_clock_that_was_set_back_does_not_stop_downloads() {
    let mut installation = Installation::new();
    installation.publish_files(&[]);
    installation.check().unwrap();

    installation.now -= A_DAY;
    installation.check().unwrap();
    assert_eq!(installation.downloads(), 2);
}

#[test]
fn a_failed_download_is_tried_again_at_the_next_check() {
    let installation = Installation::new();
    assert!(matches!(
        installation.check(),
        Err(RuleUpdateError::NotDownloaded(DownloadError::Stopped(_)))
    ));

    installation.publish_files(&[("claude.toml", &claude_rules("2026.2", "idle"))]);
    assert_eq!(installation.check().unwrap().agents, [claude()]);
}

#[test]
fn downloads_can_be_switched_off() {
    let mut installation = Installation::new();
    installation.settings.daily_agent_rules = false;

    assert_eq!(installation.check().unwrap(), InstalledRules::default());
    assert_eq!(installation.downloads(), 0);
}

#[test]
fn a_download_has_a_largest_size() {
    let accepted = vec![0; MORE_THAN_A_DOWNLOAD_MAY_HAVE - 1];
    assert_eq!(read_limited(accepted.as_slice()).unwrap(), accepted);

    let refused = vec![0; MORE_THAN_A_DOWNLOAD_MAY_HAVE];
    assert!(matches!(
        read_limited(refused.as_slice()),
        Err(DownloadError::TooLarge)
    ));
}

#[test]
fn signatures_made_by_cargo_packager_are_accepted() {
    let key = SigningKey::from_packager_text(PACKAGER_KEY).unwrap();
    let installation = Installation::trusting(key, Signer::new());
    installation.publish(SignedFile {
        contents: PACKAGER_BUNDLE.to_vec(),
        signature: PACKAGER_SIGNATURE.into(),
    });

    assert_eq!(installation.check().unwrap().agents, [claude()]);
}

#[test]
fn a_good_signature_tells_which_file_was_signed() {
    let key = SigningKey::from_packager_text(PACKAGER_KEY).unwrap();
    let mut signed = SignedFile {
        contents: PACKAGER_BUNDLE.to_vec(),
        signature: PACKAGER_SIGNATURE.into(),
    };

    assert_eq!(key.check(&signed).unwrap().0, "agent-rules.json");

    signed.contents.push(b' ');
    assert!(key.check(&signed).is_err());
}

#[test]
fn the_project_publishes_with_a_readable_key() {
    assert!(Publisher::project().is_ok());
}

#[test]
fn an_unencrypted_address_is_never_asked() {
    let source = PublishedRules {
        rules_address: "http://127.0.0.1/agent-rules.json".into(),
        signature_address: "http://127.0.0.1/agent-rules.json.sig".into(),
    };

    assert!(matches!(
        source.download(),
        Err(DownloadError::NotReached(_))
    ));
}
