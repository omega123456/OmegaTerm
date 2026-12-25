use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};

use crate::contract::events::{Event, EventReceiver};
use crate::contract::layout::Layout;
use crate::contract::problems::Problem;
use crate::folders::PersonalFolders;
use crate::settings::replace_file::{move_file, replace_file};

const THREAD_NAME: &str = "layout";
const PAUSE_BEFORE_SAVING: Duration = Duration::from_secs(1);

pub struct LayoutStore {
    layouts: Option<Sender<Layout>>,
    keeper: Option<JoinHandle<()>>,
}

pub struct LayoutListeners {
    pub events: EventReceiver,
    pub earlier_layouts: Box<dyn Fn(&Layout) + Send>,
}

pub struct OpenedLayout {
    pub store: LayoutStore,
    pub layout: Layout,
}

impl OpenedLayout {
    fn that_is_never_saved() -> Self {
        let store = LayoutStore {
            layouts: None,
            keeper: None,
        };
        Self {
            store,
            layout: Layout::default(),
        }
    }
}

impl LayoutStore {
    pub fn open(folders: &PersonalFolders, listeners: LayoutListeners) -> io::Result<OpenedLayout> {
        let file = folders.layout_file();
        let error = match read_layout(&file) {
            Ok(layout) => return Self::keeping(file, layout, listeners),
            Err(error) => error,
        };
        log::warn!("layout.toml can't be read: {:?}", error.kind());
        let kept_as = free_name_beside(&file);
        if let Err(error) = move_file(&file, &kept_as) {
            let reason = error.to_string();
            (listeners.events)(Event::ProblemFound(Problem::LayoutNotSaved { reason }));
            return Ok(OpenedLayout::that_is_never_saved());
        }
        (listeners.events)(Event::ProblemFound(Problem::DamagedLayoutKept { kept_as }));
        Self::keeping(file, Layout::default(), listeners)
    }

    fn keeping(
        file: PathBuf,
        layout: Layout,
        listeners: LayoutListeners,
    ) -> io::Result<OpenedLayout> {
        (listeners.earlier_layouts)(&layout);
        let keeper = LayoutKeeper {
            file,
            listeners,
            saved: layout.clone(),
        };
        let (layouts, received) = unbounded();
        let thread = thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || keeper.run(&received))?;
        let store = Self {
            layouts: Some(layouts),
            keeper: Some(thread),
        };
        Ok(OpenedLayout { store, layout })
    }

    pub fn save(&self, layout: Layout) {
        if let Some(layouts) = &self.layouts {
            let _ = layouts.send(layout);
        }
    }
}

impl Drop for LayoutStore {
    fn drop(&mut self) {
        self.layouts = None;
        if let Some(keeper) = self.keeper.take() {
            let _ = keeper.join();
        }
    }
}

struct LayoutKeeper {
    file: PathBuf,
    listeners: LayoutListeners,
    saved: Layout,
}

impl LayoutKeeper {
    fn run(mut self, layouts: &Receiver<Layout>) {
        while let Ok(layout) = layouts.recv() {
            let latest = latest_within_pause(layout, layouts);
            self.save(latest);
        }
    }

    fn save(&mut self, layout: Layout) {
        if layout == self.saved {
            return;
        }
        (self.listeners.earlier_layouts)(&self.saved);
        if let Err(error) = write_layout(&self.file, &layout) {
            let reason = error.to_string();
            (self.listeners.events)(Event::ProblemFound(Problem::LayoutNotSaved { reason }));
            return;
        }
        self.saved = layout;
    }
}

fn latest_within_pause(first: Layout, layouts: &Receiver<Layout>) -> Layout {
    let deadline = Instant::now() + PAUSE_BEFORE_SAVING;
    let mut latest = first;
    loop {
        match layouts.recv_deadline(deadline) {
            Ok(layout) => latest = layout,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return latest,
        }
    }
}

fn write_layout(file: &Path, layout: &Layout) -> io::Result<()> {
    let text = toml_edit::ser::to_string_pretty(layout).map_err(io::Error::other)?;
    replace_file(file, &text)
}

fn read_layout(file: &Path) -> io::Result<Layout> {
    match fs::read_to_string(file) {
        Ok(text) => toml_edit::de::from_str(&text)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Layout::default()),
        Err(error) => Err(error),
    }
}

fn free_name_beside(file: &Path) -> PathBuf {
    (1_u32..)
        .map(|number| file.with_file_name(format!("layout-damaged-{number}.toml")))
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| file.with_file_name("layout-damaged.toml"))
}
