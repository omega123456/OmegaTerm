use std::fs;
use std::io;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::contract::stored_layouts::StoredLayoutId;
use crate::settings::replace_file::{move_file, replace_file};

const FILE_ENDING: &str = "toml";
const DAMAGED_FILE_ENDING: &str = "damaged";

pub struct LayoutFolder<Content> {
    folder: PathBuf,
    content: PhantomData<Content>,
}

pub struct StoredFile<Content> {
    pub id: StoredLayoutId,
    pub content: Content,
}

pub struct FolderContents<Content> {
    pub files: Vec<StoredFile<Content>>,
    pub damaged: Vec<PathBuf>,
}

pub enum ReadFile<Content> {
    Missing,
    Found(Content),
    DamagedKept(PathBuf),
}

impl<Content: DeserializeOwned + Serialize> LayoutFolder<Content> {
    pub const fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            content: PhantomData,
        }
    }

    pub fn read(&self) -> FolderContents<Content> {
        let mut contents = FolderContents {
            files: Vec::new(),
            damaged: Vec::new(),
        };
        for file in layout_files_in(&self.folder) {
            contents.add(&file);
        }
        contents
    }

    pub fn write(&self, id: &StoredLayoutId, content: &Content) -> io::Result<()> {
        write_file(&self.file_of(id), content)
    }

    pub fn remove(&self, id: &StoredLayoutId) -> io::Result<()> {
        remove_file(&self.file_of(id))
    }

    fn file_of(&self, id: &StoredLayoutId) -> PathBuf {
        self.folder.join(format!("{id}.{FILE_ENDING}"))
    }
}

impl<Content: DeserializeOwned> FolderContents<Content> {
    fn add(&mut self, file: &Path) {
        let Some(name) = file.file_stem().and_then(|name| name.to_str()) else {
            return;
        };
        let id = StoredLayoutId::from_file_name(name);
        match read_file(file) {
            ReadFile::Found(content) => self.files.push(StoredFile { id, content }),
            ReadFile::DamagedKept(kept_as) => self.damaged.push(kept_as),
            ReadFile::Missing => {}
        }
    }
}

pub fn read_file<Content: DeserializeOwned>(file: &Path) -> ReadFile<Content> {
    let error = match read_content(file) {
        Ok(content) => return ReadFile::Found(content),
        Err(error) => error,
    };
    if error.kind() != io::ErrorKind::InvalidData {
        log_unless_missing(&error);
        return ReadFile::Missing;
    }
    let kept_as = file.with_extension(DAMAGED_FILE_ENDING);
    if let Err(error) = move_file(file, &kept_as) {
        log::warn!("a damaged layout can't be moved: {:?}", error.kind());
    }
    ReadFile::DamagedKept(kept_as)
}

pub fn write_file(file: &Path, content: &impl Serialize) -> io::Result<()> {
    let text = toml_edit::ser::to_string_pretty(content).map_err(io::Error::other)?;
    replace_file(file, &text)
}

pub fn remove_file(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn read_content<Content: DeserializeOwned>(file: &Path) -> io::Result<Content> {
    let text = fs::read_to_string(file)?;
    toml_edit::de::from_str(&text)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn log_unless_missing(error: &io::Error) {
    if error.kind() != io::ErrorKind::NotFound {
        log::warn!("a stored layout can't be read: {:?}", error.kind());
    }
}

fn layout_files_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|file| file.extension().is_some_and(|ending| ending == FILE_ENDING))
        .collect()
}
