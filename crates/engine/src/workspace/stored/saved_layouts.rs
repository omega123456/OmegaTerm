use std::io;
use std::path::PathBuf;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::contract::layout::Layout;
use crate::contract::stored_layouts::{LayoutsRequest, NamedLayout, SavedLayout, StoredLayoutId};

use super::layout_folder::{LayoutFolder, StoredFile};

#[derive(Deserialize, Serialize)]
struct SavedLayoutFile {
    name: String,
    last_used: Timestamp,
    layout: Layout,
}

pub struct SavedLayoutShelf {
    folder: LayoutFolder<SavedLayoutFile>,
    layouts: Vec<SavedLayout>,
}

pub struct OpenedLayoutShelf {
    pub shelf: SavedLayoutShelf,
    pub damaged: Vec<PathBuf>,
}

impl SavedLayoutShelf {
    pub fn open(folder: PathBuf) -> OpenedLayoutShelf {
        let folder = LayoutFolder::new(folder);
        let contents = folder.read();
        let mut shelf = Self {
            folder,
            layouts: contents.files.into_iter().map(SavedLayout::from).collect(),
        };
        shelf.put_last_used_first();
        OpenedLayoutShelf {
            shelf,
            damaged: contents.damaged,
        }
    }

    pub fn layouts(&self) -> &[SavedLayout] {
        &self.layouts
    }

    pub fn change(&mut self, request: LayoutsRequest, now: Timestamp) -> io::Result<()> {
        match request {
            LayoutsRequest::Save(named) => self.put(named.used_at(now)),
            LayoutsRequest::Rename { id, name } => self.change_one(&id, |layout| {
                layout.name = name;
            }),
            LayoutsRequest::MarkUsed(id) => self.change_one(&id, |layout| {
                layout.last_used = now;
            }),
            LayoutsRequest::Delete(id) => self.delete(&id),
        }
    }

    fn put(&mut self, layout: SavedLayout) -> io::Result<()> {
        let id = layout.id.clone();
        let file = SavedLayoutFile {
            name: layout.name.clone(),
            last_used: layout.last_used,
            layout: layout.layout.clone(),
        };
        self.folder.write(&id, &file)?;
        self.layouts.retain(|other| other.id != id);
        self.layouts.push(layout);
        self.put_last_used_first();
        Ok(())
    }

    fn change_one(
        &mut self,
        id: &StoredLayoutId,
        change: impl FnOnce(&mut SavedLayout),
    ) -> io::Result<()> {
        let Some(mut layout) = self.layouts.iter().find(|layout| layout.id == *id).cloned() else {
            return Ok(());
        };
        change(&mut layout);
        self.put(layout)
    }

    fn delete(&mut self, id: &StoredLayoutId) -> io::Result<()> {
        self.folder.remove(id)?;
        self.layouts.retain(|layout| layout.id != *id);
        Ok(())
    }

    fn put_last_used_first(&mut self) {
        self.layouts.sort_by(|one, other| {
            let by_use = other.last_used.cmp(&one.last_used);
            by_use.then_with(|| one.name.cmp(&other.name))
        });
    }
}

impl NamedLayout {
    fn used_at(self, now: Timestamp) -> SavedLayout {
        SavedLayout {
            id: self.id,
            name: self.name,
            last_used: now,
            layout: self.layout.ready_to_store(),
        }
    }
}

impl From<StoredFile<SavedLayoutFile>> for SavedLayout {
    fn from(file: StoredFile<SavedLayoutFile>) -> Self {
        Self {
            id: file.id,
            name: file.content.name,
            last_used: file.content.last_used,
            layout: file.content.layout,
        }
    }
}

impl Layout {
    pub(super) fn ready_to_store(self) -> Self {
        Self {
            loaded_from: None,
            ..self.without_agents()
        }
    }
}
