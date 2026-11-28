//! `files.rs` in a web page, which has no disk: the files held in memory,
//! the same functions on them. The page puts in what it's given or has
//! kept (`put`), and takes what's been written, to keep it: whole, for a
//! file saved (`written`), or the parts written over (`changed`), a hard
//! disk's volume being tens of megabytes for a block's change.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

thread_local! {
    static FILES: RefCell<BTreeMap<PathBuf, Vec<u8>>> = const { RefCell::new(BTreeMap::new()) };
    static WRITTEN: RefCell<BTreeSet<PathBuf>> = const { RefCell::new(BTreeSet::new()) };
    static CHANGED: RefCell<BTreeMap<PathBuf, BTreeSet<u32>>> = const { RefCell::new(BTreeMap::new()) };
    /// Folders made with nothing in them yet: the rest are their files'.
    static FOLDERS: RefCell<BTreeSet<PathBuf>> = const { RefCell::new(BTreeSet::new()) };
    static REMOVED: RefCell<BTreeSet<PathBuf>> = const { RefCell::new(BTreeSet::new()) };
}

/// A part of a file, as it's told changed.
pub const PART: usize = 64 * 1024;

fn not_found(path: &Path) -> io::Error {
    io::Error::new(
        ErrorKind::NotFound,
        format!("{}: no such file", path.display()),
    )
}

/// A file put in by the page.
pub fn put(path: &Path, bytes: Vec<u8>) {
    FILES.with_borrow_mut(|files| files.insert(path.to_path_buf(), bytes));
}

/// The files written since this was last asked, for the page to keep.
pub fn written() -> Vec<PathBuf> {
    WRITTEN.with_borrow_mut(|written| std::mem::take(written).into_iter().collect())
}

/// The files deleted since this was last asked, for the page to delete
/// too.
pub fn removed() -> Vec<PathBuf> {
    REMOVED.with_borrow_mut(|removed| std::mem::take(removed).into_iter().collect())
}

/// The files with parts written over since the page took them.
pub fn changed() -> Vec<PathBuf> {
    CHANGED.with_borrow(|changed| changed.keys().cloned().collect())
}

/// Where in the file its parts written over start, for the page to keep.
pub fn take_changed_parts(path: &Path) -> Vec<u32> {
    let parts = CHANGED.with_borrow_mut(|changed| changed.remove(path));
    parts.into_iter().flatten().collect()
}

/// The part of the file from `offset`: to the file's end, if that's nearer.
pub fn read_part(path: &Path, offset: u32) -> Option<Vec<u8>> {
    FILES.with_borrow(|files| {
        let file = files.get(path)?;
        let start = (offset as usize).min(file.len());
        Some(file[start..(start + PART).min(file.len())].to_vec())
    })
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    FILES.with_borrow(|files| files.get(path).cloned().ok_or_else(|| not_found(path)))
}

pub fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    put(path, bytes.to_vec());
    REMOVED.with_borrow_mut(|removed| removed.remove(path));
    CHANGED.with_borrow_mut(|changed| changed.remove(path));
    WRITTEN.with_borrow_mut(|written| written.insert(path.to_path_buf()));
    Ok(())
}

/// Saved now: the page's memory is quick, and there are no threads.
pub fn save_later(path: &Path, bytes: Vec<u8>) {
    let _ = save(path, &bytes);
}

/// Saved already.
pub fn all_saved() {}

pub fn read_at(path: &Path, offset: u64, length: usize) -> io::Result<Vec<u8>> {
    FILES.with_borrow(|files| {
        let file = files.get(path).ok_or_else(|| not_found(path))?;
        let start = (offset as usize).min(file.len());
        Ok(file[start..(start + length).min(file.len())].to_vec())
    })
}

pub fn write_at(path: &Path, offset: u64, bytes: &[u8]) -> io::Result<()> {
    FILES.with_borrow_mut(|files| {
        let file = files.get_mut(path).ok_or_else(|| not_found(path))?;
        let start = offset as usize;
        if file.len() < start + bytes.len() {
            file.resize(start + bytes.len(), 0);
        }
        file[start..start + bytes.len()].copy_from_slice(bytes);
        Ok::<(), io::Error>(())
    })?;
    if WRITTEN.with_borrow(|written| written.contains(path)) {
        return Ok(()); // it's going whole
    }
    let parts = (offset as usize / PART)..(offset as usize + bytes.len()).div_ceil(PART);
    CHANGED.with_borrow_mut(|changed| {
        let file = changed.entry(path.to_path_buf()).or_default();
        file.extend(parts.map(|part| (part * PART) as u32));
    });
    Ok(())
}

pub fn exists(path: &Path) -> bool {
    FILES.with_borrow(|files| files.contains_key(path))
}

pub fn size(path: &Path) -> Option<u64> {
    FILES.with_borrow(|files| files.get(path).map(|file| file.len() as u64))
}

/// Nothing is: the page's files are all its own.
pub fn read_only(path: &Path) -> io::Result<bool> {
    if exists(path) {
        Ok(false)
    } else {
        Err(not_found(path))
    }
}

/// A folder: one made, or one a file's in, however deep.
pub fn is_folder(path: &Path) -> bool {
    FOLDERS.with_borrow(|folders| folders.iter().any(|folder| folder.starts_with(path)))
        || FILES.with_borrow(|files| {
            files
                .keys()
                .any(|file| file != path && file.starts_with(path))
        })
}

/// What's in the folder at `path`: its files, and its folders, those made
/// and those its files are in.
pub fn list(path: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = BTreeSet::new();
    let mut add = |inside: &Path| {
        if let Ok(rest) = inside.strip_prefix(path)
            && let Some(first) = rest.components().next()
            && inside != path
        {
            found.insert(path.join(first));
        }
    };
    FILES.with_borrow(|files| files.keys().for_each(|file| add(file)));
    FOLDERS.with_borrow(|folders| folders.iter().for_each(|folder| add(folder)));
    Ok(found.into_iter().collect())
}

pub fn canonical(path: &Path) -> PathBuf {
    path.to_path_buf()
}

pub fn remove(path: &Path) -> io::Result<()> {
    FILES
        .with_borrow_mut(|files| files.remove(path))
        .ok_or_else(|| not_found(path))?;
    WRITTEN.with_borrow_mut(|written| written.remove(path));
    CHANGED.with_borrow_mut(|changed| changed.remove(path));
    REMOVED.with_borrow_mut(|removed| removed.insert(path.to_path_buf()));
    Ok(())
}

/// The file, or the folder and all in it, at `from` moved to `to`.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let moving: Vec<PathBuf> = FILES.with_borrow(|files| {
        files
            .keys()
            .filter(|file| file.starts_with(from))
            .cloned()
            .collect()
    });
    let folder = FOLDERS.with_borrow_mut(|folders| folders.remove(from));
    if moving.is_empty() && !folder {
        return Err(not_found(from));
    }
    for file in moving {
        let bytes = read(&file)?;
        let moved = to.join(file.strip_prefix(from).unwrap_or(Path::new("")));
        remove(&file)?;
        save(if file == from { to } else { &moved }, &bytes)?;
    }
    if folder {
        FOLDERS.with_borrow_mut(|folders| folders.insert(to.to_path_buf()));
    }
    Ok(())
}

pub fn make_folder(path: &Path) -> io::Result<()> {
    if exists(path) || is_folder(path) {
        return Err(io::Error::new(ErrorKind::AlreadyExists, "already there"));
    }
    FOLDERS.with_borrow_mut(|folders| folders.insert(path.to_path_buf()));
    Ok(())
}

/// The folder at `path` deleted, if there's nothing in it.
pub fn remove_folder(path: &Path) -> io::Result<()> {
    if FILES.with_borrow(|files| files.keys().any(|file| file.starts_with(path))) {
        return Err(io::Error::new(ErrorKind::DirectoryNotEmpty, "not empty"));
    }
    let made = FOLDERS.with_borrow_mut(|folders| {
        let inside = folders
            .iter()
            .any(|folder| folder != path && folder.starts_with(path));
        (!inside).then(|| folders.remove(path))
    });
    match made {
        Some(true) => Ok(()),
        Some(false) => Err(not_found(path)),
        None => Err(io::Error::new(ErrorKind::DirectoryNotEmpty, "not empty")),
    }
}

/// Not known: the page's files have no times.
pub fn modified(_path: &Path) -> Option<i64> {
    None
}
