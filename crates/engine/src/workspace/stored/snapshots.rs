use std::io;
use std::path::PathBuf;

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};

use crate::contract::layout::Layout;
use crate::contract::stored_layouts::{
    MOST_DAILY_SNAPSHOTS, MOST_MANUAL_SNAPSHOTS, Snapshot, Snapshots, SnapshotsRequest,
    StoredLayoutId, WayBack,
};
use crate::folders::PersonalFolders;

use super::daily_rule::DailyRule;
use super::file_names::{id_of_day, id_of_moment};
use super::layout_folder::{
    LayoutFolder, ReadFile, StoredFile, read_file, remove_file, write_file,
};

#[derive(Deserialize, Serialize)]
struct SnapshotFile {
    taken: DateTime,
    layout: Layout,
}

struct SnapshotRow {
    folder: LayoutFolder<SnapshotFile>,
    most: usize,
    snapshots: Vec<Snapshot>,
}

struct OpenedRow {
    row: SnapshotRow,
    damaged: Vec<PathBuf>,
}

pub struct SnapshotShelf {
    daily: SnapshotRow,
    manual: SnapshotRow,
    way_back: Option<WayBack>,
    way_back_file: PathBuf,
    home: PathBuf,
}

pub struct OpenedSnapshotShelf {
    pub shelf: SnapshotShelf,
    pub damaged: Vec<PathBuf>,
}

impl SnapshotShelf {
    pub fn open(folders: &PersonalFolders) -> OpenedSnapshotShelf {
        let daily = SnapshotRow::open(folders.daily_snapshots(), MOST_DAILY_SNAPSHOTS);
        let manual = SnapshotRow::open(folders.manual_snapshots(), MOST_MANUAL_SNAPSHOTS);
        let mut damaged = [daily.damaged, manual.damaged].concat();
        let way_back_file = folders.way_back_file();
        let way_back = match read_file(&way_back_file) {
            ReadFile::Found(way_back) => Some(way_back),
            ReadFile::Missing => None,
            ReadFile::DamagedKept(kept_as) => {
                damaged.push(kept_as);
                None
            }
        };
        let shelf = Self {
            daily: daily.row,
            manual: manual.row,
            way_back,
            way_back_file,
            home: folders.home(),
        };
        OpenedSnapshotShelf { shelf, damaged }
    }

    pub fn snapshots(&self) -> Snapshots {
        Snapshots {
            daily: self.daily.snapshots.clone(),
            manual: self.manual.snapshots.clone(),
            way_back: self.way_back.clone(),
        }
    }

    pub fn change(&mut self, request: SnapshotsRequest, now: DateTime) -> io::Result<()> {
        match request {
            SnapshotsRequest::Take(layout) => self.take(layout, now),
            SnapshotsRequest::KeepWayBack(way_back) => self.keep_way_back(way_back),
            SnapshotsRequest::ForgetWayBack => self.forget_way_back(),
        }
    }

    pub fn wants_daily(&self, layout: &Layout, now: DateTime) -> bool {
        let rule = DailyRule {
            newest: self.daily.snapshots.first(),
            today: now.date(),
            home: &self.home,
        };
        rule.wants(layout)
    }

    pub fn take_daily(&mut self, layout: Layout, now: DateTime) -> io::Result<()> {
        self.daily.add(Snapshot {
            id: id_of_day(now),
            taken: now,
            layout: layout.ready_to_store(),
        })
    }

    fn take(&mut self, layout: Layout, now: DateTime) -> io::Result<()> {
        let id = id_of_moment(now, &self.manual.ids());
        self.manual.add(Snapshot {
            id,
            taken: now,
            layout: layout.ready_to_store(),
        })
    }

    fn keep_way_back(&mut self, way_back: WayBack) -> io::Result<()> {
        let way_back = WayBack {
            layout: way_back.layout.without_agents(),
            ..way_back
        };
        let written = write_file(&self.way_back_file, &way_back);
        self.way_back = Some(way_back);
        written
    }

    fn forget_way_back(&mut self) -> io::Result<()> {
        self.way_back = None;
        remove_file(&self.way_back_file)
    }
}

impl SnapshotRow {
    fn open(folder: PathBuf, most: usize) -> OpenedRow {
        let folder = LayoutFolder::new(folder);
        let contents = folder.read();
        let mut row = Self {
            folder,
            most,
            snapshots: contents.files.into_iter().map(Snapshot::from).collect(),
        };
        row.put_newest_first();
        if let Err(error) = row.remove_oldest() {
            log::warn!("an old snapshot can't be removed: {:?}", error.kind());
        }
        OpenedRow {
            row,
            damaged: contents.damaged,
        }
    }

    fn ids(&self) -> Vec<&StoredLayoutId> {
        self.snapshots.iter().map(|snapshot| &snapshot.id).collect()
    }

    fn add(&mut self, snapshot: Snapshot) -> io::Result<()> {
        let file = SnapshotFile {
            taken: snapshot.taken,
            layout: snapshot.layout.clone(),
        };
        self.folder.write(&snapshot.id, &file)?;
        self.snapshots.retain(|other| other.id != snapshot.id);
        self.snapshots.insert(0, snapshot);
        self.put_newest_first();
        self.remove_oldest()
    }

    fn remove_oldest(&mut self) -> io::Result<()> {
        let kept = self.most.min(self.snapshots.len());
        self.snapshots
            .split_off(kept)
            .iter()
            .try_for_each(|oldest| self.folder.remove(&oldest.id))
    }

    fn put_newest_first(&mut self) {
        self.snapshots
            .sort_by_key(|snapshot| std::cmp::Reverse(snapshot.taken));
    }
}

impl From<StoredFile<SnapshotFile>> for Snapshot {
    fn from(file: StoredFile<SnapshotFile>) -> Self {
        Self {
            id: file.id,
            taken: file.content.taken,
            layout: file.content.layout,
        }
    }
}
