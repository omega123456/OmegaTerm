use std::cell::Cell;
use std::thread;
use std::time::{Duration, SystemTime};

use cargo_packager_updater::Update;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::channel::oneshot::{Receiver, channel};
use gpui::{App, AppContext as _, AsyncApp, Context, Entity, Task, WeakEntity};
use omegaterm_engine::agents::rule_updates::SignedFile;
use omegaterm_engine::contract::agents::Percentage;
use omegaterm_engine::contract::settings::UpdateChecks;
use omegaterm_engine::folders::PersonalFolders;
use semver::Version;

use crate::application::events::ApplicationEvent;
use crate::application::state::Application;
use crate::window::update_stage::{UpdateRequest, UpdateStage};

use super::check_times::{LastCheck, time_between};
use super::publisher::{UpdateError, UpdatePublisher};
use super::saved_update::{SavedUpdate, UpdateDescription};

const WAIT_AFTER_START: Duration = Duration::from_secs(5);
const WAIT_AFTER_CHECK: Duration = Duration::from_hours(1);
const WHOLE_PERCENTAGE: u64 = 100;

#[derive(Clone, Debug)]
pub struct UpdaterSetup {
    pub publisher: UpdatePublisher,
    pub folders: PersonalFolders,
    pub version: Version,
    pub checks_by_itself: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CheckReason {
    Schedule,
    Asked,
    AskedToDownload,
}

struct CheckAnswer {
    found: Result<Option<Update>, UpdateError>,
    reason: CheckReason,
}

pub struct Updater {
    application: WeakEntity<Application>,
    publisher: UpdatePublisher,
    version: Version,
    saved: SavedUpdate,
    last_check: LastCheck,
    checks_by_itself: bool,
    chosen_checks: UpdateChecks,
    found: Option<Update>,
    work: Option<Task<()>>,
    next_check: Option<Task<()>>,
}

pub fn start(setup: UpdaterSetup, application: &Entity<Application>, cx: &mut App) {
    let updater = cx.new(|cx| {
        let mut updater = Updater::new(setup, application, cx);
        updater.plan_next_check(WAIT_AFTER_START, cx);
        updater
    });
    let answering = updater.clone();
    cx.subscribe(application, move |_, event, cx| {
        if let ApplicationEvent::UpdateWanted(request) = event {
            answering.update(cx, |updater, cx| updater.answer(*request, cx));
        }
    })
    .detach();
    cx.observe(application, move |_, cx| {
        updater.update(cx, Updater::follow_settings);
    })
    .detach();
}

impl Updater {
    fn new(setup: UpdaterSetup, application: &Entity<Application>, cx: &Context<Self>) -> Self {
        Self {
            application: application.downgrade(),
            publisher: setup.publisher,
            version: setup.version,
            saved: SavedUpdate::in_folders(&setup.folders),
            last_check: LastCheck::in_folders(&setup.folders),
            checks_by_itself: setup.checks_by_itself,
            chosen_checks: application.read(cx).settings().general.update_checks,
            found: None,
            work: None,
            next_check: None,
        }
    }

    fn answer(&mut self, request: UpdateRequest, cx: &mut Context<Self>) {
        match request {
            UpdateRequest::Check => self.check(CheckReason::Asked, cx),
            UpdateRequest::Download => self.download(cx),
            UpdateRequest::CancelDownload => self.cancel_download(cx),
            UpdateRequest::InstallLater => self.postpone(cx),
            UpdateRequest::Restart => {}
        }
    }

    fn follow_settings(&mut self, cx: &mut Context<Self>) {
        let Some(application) = self.application.upgrade() else {
            return;
        };
        let chosen_checks = application.read(cx).settings().general.update_checks;
        if chosen_checks == self.chosen_checks {
            return;
        }
        self.chosen_checks = chosen_checks;
        self.plan_next_check(Duration::ZERO, cx);
    }

    fn plan_next_check(&mut self, shortest_wait: Duration, cx: &Context<Self>) {
        self.next_check = time_between(self.chosen_checks)
            .filter(|_| self.checks_by_itself)
            .map(|interval| {
                let wait = self.last_check.time_until_next(interval, SystemTime::now());
                check_after(wait.max(shortest_wait), cx)
            });
    }

    fn check(&mut self, reason: CheckReason, cx: &mut Context<Self>) {
        if !self.can_check(reason, cx) {
            return;
        }
        if reason != CheckReason::Schedule {
            self.show(UpdateStage::Checking, cx);
        }
        let publisher = self.publisher.clone();
        let version = self.version.clone();
        let looking = on_own_thread(move || publisher.find_newer_than(&version));
        self.work = Some(cx.spawn(async move |updater, cx| {
            let answer = CheckAnswer {
                found: looking.await.unwrap_or(Err(UpdateError::Interrupted)),
                reason,
            };
            let _ = updater.update(cx, |updater, cx| updater.receive(answer, cx));
        }));
    }

    fn can_check(&self, reason: CheckReason, cx: &Context<Self>) -> bool {
        let is_asked_for = reason != CheckReason::Schedule;
        match self.stage(cx) {
            UpdateStage::Downloading { .. }
            | UpdateStage::Ready { .. }
            | UpdateStage::Postponed { .. } => false,
            UpdateStage::Failed => is_asked_for,
            _ => is_asked_for || self.work.is_none(),
        }
    }

    fn receive(&mut self, answer: CheckAnswer, cx: &mut Context<Self>) {
        self.work = None;
        match answer.found {
            Ok(found) => {
                self.remember_check();
                self.found = found;
                self.show_found(answer.reason, cx);
            }
            Err(problem) => {
                log::warn!("The check for a new version did not work: {problem}");
                self.show_failed_check(answer.reason, cx);
            }
        }
        self.plan_next_check(WAIT_AFTER_CHECK, cx);
    }

    fn remember_check(&self) {
        if let Err(problem) = self.last_check.remember(SystemTime::now()) {
            log::warn!("The time of the check for a new version was not saved: {problem}");
        }
    }

    fn show_found(&mut self, reason: CheckReason, cx: &mut Context<Self>) {
        let Some(update) = &self.found else {
            self.show(UpdateStage::UpToDate, cx);
            return;
        };
        if reason == CheckReason::AskedToDownload {
            self.download(cx);
            return;
        }
        let version = update.version.clone();
        self.show(UpdateStage::Available { version }, cx);
    }

    fn show_failed_check(&self, reason: CheckReason, cx: &mut Context<Self>) {
        match reason {
            CheckReason::Schedule => {}
            CheckReason::Asked => self.show(UpdateStage::NotReached, cx),
            CheckReason::AskedToDownload => self.show(UpdateStage::Failed, cx),
        }
    }

    fn download(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.found.clone() else {
            self.check(CheckReason::AskedToDownload, cx);
            return;
        };
        let version = update.version.clone();
        self.show(downloading_stage(&version, Percentage::limited(0)), cx);
        let (report, reports) = unbounded();
        let progress = ShownProgress { version, reports };
        let download = Download {
            update,
            publisher: self.publisher.clone(),
            saved: self.saved.clone(),
        };
        let downloading = on_own_thread(move || download.run(report));
        self.work = Some(cx.spawn(async move |updater, cx| {
            progress.follow(&updater, cx).await;
            let downloaded = downloading.await.unwrap_or(Err(UpdateError::Interrupted));
            let _ = updater.update(cx, |updater, cx| updater.finish_download(downloaded, cx));
        }));
    }

    fn finish_download(
        &mut self,
        downloaded: Result<UpdateDescription, UpdateError>,
        cx: &mut Context<Self>,
    ) {
        self.work = None;
        match downloaded.and_then(|description| self.keep(&description)) {
            Ok(version) => self.show(UpdateStage::Ready { version }, cx),
            Err(problem) => {
                log::error!("The update was refused: {problem}");
                self.found = None;
                self.show(UpdateStage::Failed, cx);
            }
        }
    }

    fn keep(&self, description: &UpdateDescription) -> Result<String, UpdateError> {
        self.saved.finish(description)?;
        Ok(description.version.to_string())
    }

    fn cancel_download(&mut self, cx: &mut Context<Self>) {
        let is_downloading = matches!(self.stage(cx), UpdateStage::Downloading { .. });
        let Some(update) = self.found.as_ref().filter(|_| is_downloading) else {
            return;
        };
        let version = update.version.clone();
        self.work = None;
        self.show(UpdateStage::Available { version }, cx);
    }

    fn postpone(&self, cx: &mut Context<Self>) {
        if let UpdateStage::Ready { version } = self.stage(cx) {
            self.show(UpdateStage::Postponed { version }, cx);
        }
    }

    fn show(&self, stage: UpdateStage, cx: &mut Context<Self>) {
        let _ = self
            .application
            .update(cx, |application, cx| application.show_update(stage, cx));
    }

    fn stage(&self, cx: &App) -> UpdateStage {
        self.application
            .upgrade()
            .map(|application| application.read(cx).strip().update.clone())
            .unwrap_or_default()
    }
}

fn on_own_thread<Answer: Send + 'static>(
    work: impl FnOnce() -> Answer + Send + 'static,
) -> Receiver<Answer> {
    let (sender, answer) = channel();
    thread::spawn(move || {
        let _ = sender.send(work());
    });
    answer
}

fn check_after(wait: Duration, cx: &Context<Updater>) -> Task<()> {
    let timer = cx.background_executor().timer(wait);
    cx.spawn(
        async move |updater: WeakEntity<Updater>, cx: &mut AsyncApp| {
            timer.await;
            let _ = updater.update(cx, |updater, cx| {
                updater.plan_next_check(WAIT_AFTER_CHECK, cx);
                updater.check(CheckReason::Schedule, cx);
            });
        },
    )
}

fn downloading_stage(version: &str, percentage: Percentage) -> UpdateStage {
    UpdateStage::Downloading {
        version: version.into(),
        percentage,
    }
}

struct ShownProgress {
    version: String,
    reports: UnboundedReceiver<Percentage>,
}

impl ShownProgress {
    async fn follow(mut self, updater: &WeakEntity<Updater>, cx: &mut AsyncApp) {
        while let Some(percentage) = self.reports.next().await {
            let stage = downloading_stage(&self.version, percentage);
            let _ = updater.update(cx, |updater, cx| updater.show(stage, cx));
        }
    }
}

struct Download {
    update: Update,
    publisher: UpdatePublisher,
    saved: SavedUpdate,
}

impl Download {
    fn run(self, reports: UnboundedSender<Percentage>) -> Result<UpdateDescription, UpdateError> {
        let report = ProgressReport::to(reports.clone());
        let version = Version::parse(&self.update.version)?;
        let contents = self.update.download_extended(
            move |received, whole_size| report.add(received, whole_size),
            || {},
        )?;
        if reports.is_closed() {
            return Err(UpdateError::Interrupted);
        }
        let signed = SignedFile {
            contents,
            signature: self.update.signature,
        };
        self.publisher.check(&version, &signed)?;
        self.saved.write_package(&signed.contents)?;
        Ok(UpdateDescription {
            version,
            signature: signed.signature,
        })
    }
}

struct ProgressReport {
    received: Cell<u64>,
    reported: Cell<Percentage>,
    receiver: UnboundedSender<Percentage>,
}

impl ProgressReport {
    fn to(receiver: UnboundedSender<Percentage>) -> Self {
        Self {
            received: Cell::new(0),
            reported: Cell::new(Percentage::limited(0)),
            receiver,
        }
    }

    fn add(&self, newly_received: usize, whole_size: Option<u64>) {
        let received = self.received.get() + u64::try_from(newly_received).unwrap_or_default();
        self.received.set(received);
        let percentage = percentage_of(received, whole_size.unwrap_or_default());
        if self.reported.replace(percentage) != percentage {
            let _ = self.receiver.unbounded_send(percentage);
        }
    }
}

fn percentage_of(received: u64, whole_size: u64) -> Percentage {
    let percentage = (received * WHOLE_PERCENTAGE)
        .checked_div(whole_size)
        .unwrap_or_default();
    Percentage::limited(u8::try_from(percentage).unwrap_or(u8::MAX))
}
