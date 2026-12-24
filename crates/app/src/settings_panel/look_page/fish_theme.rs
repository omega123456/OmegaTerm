use std::path::PathBuf;

use futures::channel::oneshot::Receiver;
use gpui::{
    BackgroundExecutor, Context, Div, IntoElement as _, ParentElement as _, PathPromptOptions,
    StatefulInteractiveElement as _, Styled as _, Task, div,
};
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::layout::ColourOwner;
use omegaterm_engine::settings::colour_sections::ColourSection;
use omegaterm_engine::settings::fish_theme_file::{export_fish_theme, import_fish_theme};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::settings_view::ImportedColours;
use crate::settings_panel::controls::{hint, wide_button};

use super::LookPage;
use super::fish_theme_outcome::FishThemeOutcome;

const GAP: f32 = 8.0;
const SUGGESTED_FILE: &str = "omegaterm.theme";
const FILE_HINT: &str =
    "Export saves these colours as a fish theme file. Import also reads themes made for fish.";

type FileDialog<Chosen> = Receiver<gpui::Result<Option<Chosen>>>;
type ReadColours = Result<ImportedColours, FishThemeOutcome>;

#[derive(Default)]
pub(super) struct FishThemeWork {
    outcome: Option<FishThemeOutcome>,
    running: Option<Task<()>>,
}

impl FishThemeWork {
    pub fn forget_outcome(&mut self) {
        self.outcome = None;
    }

    fn start(&mut self, work: Task<()>) {
        self.forget_outcome();
        self.running = Some(work);
    }
}

struct FileWork {
    palette: ColourPalette,
    owner: Option<ColourOwner>,
    executor: BackgroundExecutor,
}

impl FileWork {
    async fn export(self, dialog: FileDialog<PathBuf>) -> Option<FishThemeOutcome> {
        let file = match answer_of(dialog).await? {
            Ok(file) => file,
            Err(refusal) => return Some(refusal),
        };
        let palette = self.palette;
        let saving = self.executor.spawn(async move {
            let saved = export_fish_theme(&file, &palette);
            FishThemeOutcome::of_export(&saved, &file)
        });
        Some(saving.await)
    }

    async fn import(self, dialog: FileDialog<Vec<PathBuf>>) -> Option<ReadColours> {
        let files = match answer_of(dialog).await? {
            Ok(files) => files,
            Err(refusal) => return Some(Err(refusal)),
        };
        let file = files.into_iter().next()?;
        let palette = self.palette;
        let reading = self
            .executor
            .spawn(async move { import_fish_theme(&file, &palette) });
        let owner = self.owner;
        let read = reading
            .await
            .map(|colours| ImportedColours { colours, owner })
            .map_err(|problem| FishThemeOutcome::refusal(problem.to_string()));
        Some(read)
    }
}

async fn answer_of<Chosen>(dialog: FileDialog<Chosen>) -> Option<Result<Chosen, FishThemeOutcome>> {
    let answer = dialog.await.ok()?;
    answer
        .map_err(|problem| {
            FishThemeOutcome::refusal(format!("The file window can't be opened. {problem}."))
        })
        .transpose()
}

impl LookPage {
    pub(super) fn fish_theme_controls(
        &self,
        colours: &WindowColours,
        cx: &Context<Self>,
    ) -> Option<Div> {
        if self.colours_shown.section != ColourSection::Fish {
            return None;
        }
        let export = wide_button("export-fish-colours", "Export", colours)
            .aria_label("Export fish colours")
            .on_click(cx.listener(|page, _, _, cx| page.export_fish_theme(cx)));
        let import = wide_button("import-fish-colours", "Import", colours)
            .aria_label("Import fish colours")
            .on_click(cx.listener(|page, _, _, cx| page.import_fish_theme(cx)));
        let half = || div().flex_1().min_w_0();
        let buttons = div()
            .flex()
            .gap(sized(GAP))
            .child(half().child(export))
            .child(half().child(import));
        let text_above = match &self.fish_theme.outcome {
            Some(outcome) => outcome.drawn(colours).into_any_element(),
            None => hint(FILE_HINT, colours).into_any_element(),
        };
        Some(div().child(text_above).child(buttons))
    }

    fn file_work(&self, cx: &Context<Self>) -> FileWork {
        let application = self.application.read(cx);
        let scope = self.colours_shown.scope;
        FileWork {
            palette: scope.palette(application),
            owner: scope.owner(application),
            executor: cx.background_executor().clone(),
        }
    }

    fn export_fish_theme(&mut self, cx: &mut Context<Self>) {
        let work = self.file_work(cx);
        let home = self.application.read(cx).home();
        let dialog = cx.prompt_for_new_path(home, Some(SUGGESTED_FILE));
        let exporting = cx.spawn(async move |page, cx| {
            let outcome = work.export(dialog).await;
            let _ = page.update(cx, |page, cx| page.show_outcome(outcome, cx));
        });
        self.fish_theme.start(exporting);
        cx.notify();
    }

    fn import_fish_theme(&mut self, cx: &mut Context<Self>) {
        let work = self.file_work(cx);
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });
        let importing = cx.spawn(async move |page, cx| {
            let read = work.import(dialog).await;
            let _ = page.update(cx, |page, cx| page.finish_import(read, cx));
        });
        self.fish_theme.start(importing);
        cx.notify();
    }

    fn finish_import(&mut self, read: Option<ReadColours>, cx: &mut Context<Self>) {
        let outcome = read.map(|read| match read {
            Ok(imported) => self.use_colours(imported, cx),
            Err(refusal) => refusal,
        });
        self.show_outcome(outcome, cx);
    }

    fn use_colours(&self, imported: ImportedColours, cx: &mut Context<Self>) -> FishThemeOutcome {
        let count = imported.colours.len();
        let used = self.application.update(cx, |application, cx| {
            application.use_imported_colours(imported, cx)
        });
        match used {
            Ok(()) => FishThemeOutcome::of_import(count),
            Err(problem) => FishThemeOutcome::refusal(problem.to_string()),
        }
    }

    fn show_outcome(&mut self, outcome: Option<FishThemeOutcome>, cx: &mut Context<Self>) {
        self.fish_theme.outcome = outcome;
        cx.notify();
    }
}
