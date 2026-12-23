use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::TestAppContext;
use omegaterm_app::updates::publisher::UpdatePublisher;
use omegaterm_app::updates::saved_update::SavedUpdate;
use omegaterm_app::updates::updater::{self, UpdaterSetup};
use omegaterm_app::window::update_stage::{UpdateRequest, UpdateStage};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::settings::{Settings, UpdateChecks};
use omegaterm_engine::folders::PersonalFolders;
use semver::Version;
use tempfile::TempDir;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

use super::feed_server::FeedServer;
use super::signed_package::Signer;

const LONGEST_WAIT: Duration = Duration::from_secs(8);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(5);
pub const RUNNING_VERSION: Version = Version::new(0, 3, 0);
pub const NEW_VERSION: &str = "0.4.0";
const PACKAGE_BYTES: usize = 1_000_000;
pub const PACKAGE: &[u8] = &[b'n'; PACKAGE_BYTES];

pub struct UpdateTester<'test> {
    pub window: WindowTester<'test>,
    pub server: FeedServer,
    pub signer: Signer,
    pub folders: PersonalFolders,
    _home: TempDir,
}

pub fn package_name(version: &str) -> String {
    format!("omegaTerm_{version}_aarch64.app.tar.gz")
}

fn settings_with(checks: UpdateChecks) -> Settings {
    let mut settings = Settings::default();
    settings.general.update_checks = checks;
    settings
}

impl<'test> UpdateTester<'test> {
    pub fn asking_only(cx: &'test mut TestAppContext) -> Self {
        Self::with_checks(UpdateChecks::Off, cx)
    }

    pub fn with_checks(checks: UpdateChecks, cx: &'test mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let home = TempDir::new().unwrap();
        let folders = PersonalFolders::in_home(home.path());
        folders.create().unwrap();
        let server = FeedServer::start();
        let signer = Signer::new();
        let setup = SampleSetup {
            settings: settings_with(checks),
            ..SampleSetup::default()
        };
        let window = WindowTester::open(setup, cx);
        let updates = UpdaterSetup {
            publisher: UpdatePublisher {
                feed: server.feed(),
                key: signer.public_key(),
            },
            folders: folders.clone(),
            version: RUNNING_VERSION,
            checks_by_itself: true,
        };
        let application = window.application.clone();
        window
            .cx
            .update(|_, cx| updater::start(updates, &application, cx));
        Self {
            window,
            server,
            signer,
            folders,
            _home: home,
        }
    }

    pub fn publish_new_version(&self) {
        let signed = self.signer.sign(PACKAGE, &package_name(NEW_VERSION));
        self.server.publish(NEW_VERSION, &signed);
    }

    pub fn choose_checks(&mut self, checks: UpdateChecks) {
        let settings = Arc::new(settings_with(checks));
        self.window.receive(Event::SettingsChanged(settings));
    }

    pub fn stage(&mut self) -> UpdateStage {
        self.window
            .application
            .read_with(self.window.cx, |application, _| {
                application.strip().update.clone()
            })
    }

    pub fn ask(&mut self, request: UpdateRequest) {
        self.window
            .change(|application, cx| application.answer_update(request, cx));
    }

    pub fn wait_for(&mut self, wanted: &UpdateStage) {
        self.wait_until(&format!("{wanted:?}"), |tester| tester.stage() == *wanted);
    }

    pub fn wait_until(&mut self, what: &str, is_true: impl Fn(&mut Self) -> bool) {
        let give_up = Instant::now() + LONGEST_WAIT;
        while !is_true(self) {
            let stage = self.stage();
            assert!(
                Instant::now() < give_up,
                "waited in vain until {what}, stayed at {stage:?}"
            );
            std::thread::sleep(TIME_BETWEEN_LOOKS);
            self.window.cx.run_until_parked();
        }
    }

    pub fn saved(&self) -> SavedUpdate {
        SavedUpdate::in_folders(&self.folders)
    }
}

pub fn available() -> UpdateStage {
    UpdateStage::Available {
        version: NEW_VERSION.into(),
    }
}

pub fn ready() -> UpdateStage {
    UpdateStage::Ready {
        version: NEW_VERSION.into(),
    }
}
