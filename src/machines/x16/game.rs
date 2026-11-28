//! An X16 game, played from its folder, device 8 (`host_fs`): its folder
//! is where its files are, and what it writes goes there, beside them, as
//! x16emu has a game run from its folder.
//!
//! A zip's unpacked into a folder of its name in the X16's folder, with
//! the saves (`saves/x16/GAME/`), never into the library, the first time
//! it's played, and played from there: a zip can't be written. Played
//! again, what's not in the folder of the zip's is unpacked again; and a
//! zip newer than a file in the folder (a new version of the game) has its
//! own in its place, if it's not the same; the rest's left as it is, the
//! game's own. A zip with one folder holding all of it is that folder's
//! files. With no saves kept apart (the web page's), beside the zip.
//!
//! Its program's one that loads where BASIC's do, `$0801`, named .PRG or
//! with no ending: at the top, or with none there, in the folder nearest
//! it, as a card's whole contents have it (Veranda's VERANDA/, beside
//! DOCUMENTS/); of those, one its name's part of the game's, or the
//! shortest. It's run from in its folder. A game with an AUTOBOOT.X16 is
//! run by it, as the ROM runs it.
//!
//! The card Open Bus made for a game before, as it played them from cards,
//! has what the game saved on it moved into its folder, and is gone.

use super::card::{self, CardFile};

/// The folder on a card Open Bus made that was the X16's files, shared by
/// every card, copied on and off it: not the game's.
const SHARED_ON_CARD: &str = "FILES";
use crate::host::files;
use std::path::{Path, PathBuf};

/// A game's folder as device 8 has it: the folder, the folder it's started
/// in, and its program, to be loaded and run, unless it has an
/// AUTOBOOT.X16.
#[derive(Debug, PartialEq, Eq)]
pub struct Played {
    pub root: PathBuf,
    pub start_in: PathBuf,
    pub program: Option<PathBuf>,
}

/// Its letters and digits, upper case: a name, to compare.
fn plain(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Of the `programs` in a game named `name`, by their paths from its top,
/// folders by `/`, the one it's run by.
pub fn chosen<'a>(name: &str, programs: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let wanted = plain(name);
    programs.min_by_key(|path| {
        let file = path.rsplit('/').next().unwrap_or(path);
        let stem = plain(file.rsplit_once('.').map_or(file, |(stem, _)| stem));
        (
            path.matches('/').count(),
            !wanted.contains(&stem),
            path.len(),
            path.to_string(),
        )
    })
}

/// The one folder all of `paths` are in, if they're all in one.
pub fn one_folder<'a>(paths: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut folder: Option<&str> = None;
    for path in paths {
        let (first, _) = path.split_once('/')?;
        if folder.is_some_and(|folder| folder != first) {
            return None;
        }
        folder = Some(first);
    }
    folder.map(str::to_string)
}

/// A zip's files, as they're unpacked: not its folders, nor a card's image
/// (as a game may come with, for x16emu), and out of the one folder
/// holding them all, if one does.
pub fn zip_files(bytes: &[u8]) -> Result<Vec<CardFile>, String> {
    let mut files = crate::host::zip::all_files(bytes)?;
    files.retain(|(path, bytes)| !path.ends_with('/') && !card::is_card_image(bytes));
    if let Some(folder) = one_folder(files.iter().map(|(path, _)| path.as_str())) {
        for (path, _) in &mut files {
            *path = path[folder.len() + 1..].to_string();
        }
    }
    Ok(files)
}

/// Where in `folder` the zip's file at `path` goes: nowhere, if its path
/// would go out of it.
fn inside(folder: &Path, path: &str) -> Option<PathBuf> {
    let mut at = folder.to_path_buf();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return None,
            part => at.push(part),
        }
    }
    (at != folder).then_some(at)
}

/// The zip at `zip` unpacked into its folder, `unpacked_into`: what's in
/// the folder already left as it is, unless the zip's newer and its own's
/// not the same. The folder.
pub fn unpack(zip: &Path) -> Result<PathBuf, String> {
    let shown = zip.display();
    let bytes = files::read(zip).map_err(|e| format!("{shown}: {e}"))?;
    let unpacked = zip_files(&bytes).map_err(|e| format!("{shown}: {e}"))?;
    let folder = unpacked_into(zip);
    let zip_time = files::modified(zip);
    let into = |folder: &Path| -> std::io::Result<()> {
        for (path, bytes) in &unpacked {
            let Some(at) = inside(folder, path) else {
                continue;
            };
            let older = zip_time
                .zip(files::modified(&at))
                .is_some_and(|(zip, file)| zip > file);
            let wanted =
                !files::exists(&at) || older && files::read(&at).is_ok_and(|there| there != *bytes);
            if wanted {
                files::save(&at, bytes)?;
            }
        }
        Ok(())
    };
    if files::exists(&folder) && !files::is_folder(&folder) {
        return Err(format!("{}: a file, not a folder", folder.display()));
    }
    into(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    Ok(folder)
}

/// Where the zip at `zip` is unpacked: a folder of its name in the X16's
/// folder, where saves are kept; with none kept apart, beside it.
#[cfg(not(target_arch = "wasm32"))]
pub fn unpacked_into(zip: &Path) -> PathBuf {
    let beside = zip.with_extension("");
    match zip.file_stem() {
        Some(name) => crate::host::saves::machine(&name.to_string_lossy(), &beside),
        None => beside,
    }
}

#[cfg(target_arch = "wasm32")]
pub fn unpacked_into(zip: &Path) -> PathBuf {
    zip.with_extension("")
}

/// The folders and files in `folder`, however deep, by their paths from
/// it, folders by `/`.
fn walk(folder: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut folders = vec![(folder.to_path_buf(), String::new())];
    while let Some((at, prefix)) = folders.pop() {
        for entry in files::list(&at).unwrap_or_default() {
            let Some(name) = entry
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
            else {
                continue;
            };
            let inside = format!("{prefix}{name}");
            if files::is_folder(&entry) {
                folders.push((entry, format!("{inside}/")));
            } else {
                found.push((inside, entry));
            }
        }
    }
    found
}

/// The program the game named `name` in `folder` is run by, as `chosen`
/// has it, by its path from the folder.
pub fn program_in(name: &str, folder: &Path) -> Option<PathBuf> {
    let found = walk(folder);
    let programs = found.iter().filter(|(path, at)| {
        let start = files::read_at(at, 0, 2).unwrap_or_default();
        card::is_program(path, &start)
    });
    let paths: Vec<&str> = programs.map(|(path, _)| path.as_str()).collect();
    let program = chosen(name, paths.into_iter())?;
    found
        .iter()
        .find(|(path, _)| path == program)
        .map(|(_, at)| at.clone())
}

/// The game at `game` as it's played: a zip unpacked, and its folder's; a
/// folder's; or a program's, its folder's, and run, the folder's program,
/// if its folder's all its game's (`super::game_of`), else itself.
pub fn played(game: &Path) -> Result<Played, String> {
    let shown = game.display();
    let is_zip = !files::is_folder(game)
        && game
            .extension()
            .is_some_and(|ending| ending.eq_ignore_ascii_case("zip"));
    let (root, program) = if is_zip {
        (unpack(game)?, None)
    } else if files::is_folder(game) {
        (game.to_path_buf(), None)
    } else {
        // A program's folder, as its name has it; the folder it's run in,
        // with none (the page's files', which have no folder).
        let folder = game
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty());
        let here = if cfg!(target_arch = "wasm32") {
            ""
        } else {
            "."
        };
        let root = folder.map_or_else(|| PathBuf::from(here), Path::to_path_buf);
        let program = (super::game_of(game) == game).then(|| game.to_path_buf());
        (root, program)
    };
    let autoboot = files::list(&root)
        .unwrap_or_default()
        .into_iter()
        .any(|entry| {
            entry
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("AUTOBOOT.X16"))
        });
    if autoboot {
        return Ok(Played {
            start_in: root.clone(),
            root,
            program: None,
        });
    }
    let name = super::game_name(game);
    let program = program
        .or_else(|| program_in(&name, &root))
        .ok_or_else(|| format!("{shown}: no program in it, a file that loads at $0801"))?;
    let start_in = program
        .parent()
        .map_or_else(|| root.clone(), Path::to_path_buf);
    Ok(Played {
        root,
        start_in,
        program: Some(program),
    })
}

/// What the game at `game` saved on the card Open Bus made for it, at
/// `card`, moved into its folder, `root`: the files not of the game, and
/// those of it changed, if the card's of the game as it is (it's not been
/// changed since); not what's in its FILES, the X16's files shared, nor
/// the AUTOBOOT.X16 made for it. The card's gone then. One Open Bus didn't
/// make is left as it is; with no game (the X16's own card), what's not in
/// the folder's moved.
pub fn move_card(card: &Path, game: Option<&Path>, root: &Path) -> Result<(), String> {
    let shown = card.display();
    if !files::exists(card) {
        return Ok(());
    }
    let image = files::read(card).map_err(|e| format!("{shown}: {e}"))?;
    let made = card::made(&image);
    if made == card::Made::Other {
        return Ok(());
    }
    // The game's files as its card was made from them, if they're as they
    // were then.
    let made_of = game.and_then(|game| {
        let name = super::game_name(game);
        let of = card::game(&name, super::game_files(&super::game_of(game)).ok()?).ok()?;
        (card::Made::Game(card::fingerprint(&of.files)) == made).then_some(of.files)
    });
    let ours = |path: &str| {
        path.split('/')
            .next()
            .is_some_and(|first| first.eq_ignore_ascii_case(SHARED_ON_CARD))
    };
    for (path, bytes) in card::files_of(&image).map_err(|e| format!("{shown}: {e}"))? {
        if path.ends_with('/') || ours(&path) {
            continue;
        }
        let Some(at) = inside(root, &path) else {
            continue;
        };
        let of_game = made_of
            .as_ref()
            .and_then(|files| files.iter().find(|(made, _)| *made == path));
        let made_autoboot = path.eq_ignore_ascii_case("AUTOBOOT.X16") && !files::exists(&at);
        let wanted = match of_game {
            _ if made_autoboot => false,
            Some((_, made)) => *made != bytes,
            None => !files::exists(&at),
        };
        if wanted {
            files::save(&at, &bytes).map_err(|e| format!("{}: {e}", at.display()))?;
        }
    }
    files::remove(card).map_err(|e| format!("{shown}: {e}"))
}
