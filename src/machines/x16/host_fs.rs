//! The X16's device 8 as a folder of the host's, as x16emu's HostFS has it
//! (ieee.c, BSD-2, Michael Steil et al): the KERNAL's calls to the IEEE
//! bus, LISTEN and TALK, their secondary addresses, a byte in and out,
//! MACPTR's and MCIOUT's blocks, UNLISTEN and UNTALK, done here for its
//! unit, in place of the SD card's DOS. Its files are the folder's, its
//! folders the folder's: LOAD and SAVE, OPEN's reads, writes, appends and
//! both at once (`,R` `,W` `,A` `,M`), the directory (`$`, and CMDR-DOS's
//! `$=T`, `$=L`, `$:MATCH*=P`, `$=D`, `$=C`, and a folder's, `$/SUB/:*`,
//! which x16emu doesn't have), and the command channel's
//! CD, MD, RD, R, S, P, T, I, U0> and UI. Names are ISO-8859-15, as the
//! X16 has them, matched as FAT matches them, whatever their case, and
//! with `*` and `?`; nothing outside the folder's reached.
//!
//! A file open is held whole, and written back as it's closed (or as the
//! X16 is stopped), each time all at once, so it's never half written.
//! A folder that can't be written gives WRITE PROTECT ON, as a card
//! that's locked does; x16emu says FILE NOT FOUND. Its directory is in
//! order of name; a folder's size, 0 blocks, as a card's are.

use crate::host::files;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The X16's memory, as MACPTR and MCIOUT read and write it, its RAM bank
/// moved on through `$00` past `$BFFF`.
pub trait Memory {
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, value: u8);
}

/// What a call came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    /// Not the folder's (another unit's): the KERNAL's to do.
    NotOurs,
    /// Done: the KERNAL's STATUS set to this, if there's one.
    Status(Option<u8>),
    /// Done, but not as a block (MACPTR's, MCIOUT's): the carry set, for
    /// the KERNAL to go a byte at a time.
    Unsupported,
}

/// What a name's looked for as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    Any,
    File,
    Folder,
}

/// A file open: all of it, where it's read or written from, whether it's
/// been written.
struct Open {
    path: PathBuf,
    bytes: Vec<u8>,
    at: usize,
    written: bool,
}

#[derive(Default)]
struct Channel {
    name: Vec<u8>,
    read: bool,
    write: bool,
    file: Option<Open>,
}

const BLOCKS_FREE: &[u8] = b"BLOCKS FREE.";
const NAME_MOST: usize = 79;

pub struct HostFs {
    root: PathBuf,
    start_in: PathBuf,
    cwd: PathBuf,
    pub unit: u8,
    listening: bool,
    talking: bool,
    opening: bool,
    channel: usize,
    command: Vec<u8>,
    error: Vec<u8>,
    error_at: usize,
    /// The error flag, as CMDR-DOS keeps it for the KERNAL.
    pub error_flag: bool,
    channels: Vec<Channel>,
    listing: Vec<u8>,
    listing_at: usize,
    /// The program `LOAD":*"` loads, once, as x16emu's -prg has it; and
    /// the one given, for after a reset.
    program: Option<PathBuf>,
    given: Option<PathBuf>,
    /// The activity flag, as it's kept for the KERNAL; and whether it's
    /// been busy since asked, for the drive's light.
    pub active: bool,
    pub used: bool,
}

/// Unicode's character for ISO-8859-15's `byte`.
fn from_iso(byte: u8) -> char {
    match byte {
        0xA4 => '€',
        0xA6 => 'Š',
        0xA8 => 'š',
        0xB4 => 'Ž',
        0xB8 => 'ž',
        0xBC => 'Œ',
        0xBD => 'œ',
        0xBE => 'Ÿ',
        _ => byte as char,
    }
}

/// ISO-8859-15's byte for `c`, `?` if it has none.
fn to_iso(c: char) -> u8 {
    match c {
        '€' => 0xA4,
        'Š' => 0xA6,
        'š' => 0xA8,
        'Ž' => 0xB4,
        'ž' => 0xB8,
        'Œ' => 0xBC,
        'œ' => 0xBD,
        'Ÿ' => 0xBE,
        '\u{A4}' | '\u{A6}' | '\u{A8}' | '\u{B4}' | '\u{B8}' | '\u{BC}' | '\u{BD}' | '\u{BE}' => {
            b'?'
        }
        c if (c as u32) < 0x100 => c as u8,
        _ => b'?',
    }
}

fn iso_text(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| from_iso(byte)).collect()
}

/// A host's name as the X16 is shown it: in ISO-8859-15, what FAT can't
/// have in a name `?`.
fn shown_name(name: &str) -> Vec<u8> {
    name.chars()
        .map(|c| match c {
            ',' | '"' | '*' | ':' | '\\' | '<' | '>' | '|' => b'?',
            c => to_iso(c),
        })
        .collect()
}

/// `c` in lower case, as x16emu folds names: ASCII's and ISO's letters.
fn fold(c: char) -> char {
    match c {
        'A'..='Z' | '\u{C0}'..='\u{DE}' => char::from_u32(c as u32 + 0x20).unwrap_or(c),
        'Š' => 'š',
        'Ž' => 'ž',
        'Œ' => 'œ',
        'Ÿ' => 'ÿ',
        c => c,
    }
}

/// Whether `name` is what `pattern` asks for, as x16emu matches them:
/// letters whatever their case, `?` any one, `*` all the rest.
fn matches(pattern: &str, name: &str) -> bool {
    let (pattern, name): (Vec<char>, Vec<char>) =
        (pattern.chars().collect(), name.chars().collect());
    let (mut i, mut j) = (0, 0);
    while j < pattern.len() && i < name.len() {
        match pattern[j] {
            '*' => return true,
            '?' => {}
            c if fold(c) != fold(name[i]) => break,
            _ => {}
        }
        i += 1;
        j += 1;
    }
    i == name.len() && (j == pattern.len() || pattern.get(j) == Some(&'*'))
}

/// The error CMDR-DOS says for `e`.
fn error_text(e: u8) -> &'static str {
    match e {
        0x00 => " OK",
        0x01 => " FILES SCRATCHED",
        0x02 => "PARTITION SELECTED",
        0x20 => "READ ERROR",
        0x25 => "WRITE ERROR",
        0x26 => "WRITE PROTECT ON",
        0x30..=0x32 => "SYNTAX ERROR",
        0x33 => "ILLEGAL FILENAME",
        0x34 => "EMPTY FILENAME",
        0x39 => "SUBDIRECTORY NOT FOUND",
        0x49 => "INVALID FORMAT",
        0x62 => " FILE NOT FOUND",
        0x63 => "FILE EXISTS",
        0x70 => "NO CHANNEL",
        0x71 => "DIRECTORY ERROR",
        0x72 => "PARTITION FULL",
        0x73 => "HOST FS V1.0 X16",
        0x74 => "DRIVE NOT READY",
        0x75 => "FORMAT ERROR",
        0x77 => "SELECTED PARTITION ILLEGAL",
        _ => "",
    }
}

/// The error a host's failing to write is: a folder that can't be
/// written's WRITE PROTECT ON; the rest, as x16emu has them, `otherwise`.
fn write_error(error: &std::io::Error, otherwise: u8) -> u8 {
    match error.kind() {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => 0x26,
        _ => otherwise,
    }
}

/// The name in `name`, as CMDR-DOS parses one: `[@][0-9][/path/:]name`,
/// or, for a folder's (`dirs`), `[/path/:]name`; whether it's to be
/// written over. None if its path's broken.
fn parse_name(name: &[u8], dirs: bool) -> Option<(Vec<u8>, bool)> {
    let Some(colon) = name.iter().position(|&c| c == b':') else {
        return Some((name.to_vec(), false));
    };
    let (mut i, mut overwrite) = (0, false);
    if !dirs {
        if name.first() == Some(&b'@') {
            overwrite = true;
            i += 1;
        }
        while name.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
    }
    let mut parsed = Vec::new();
    if name.get(i) == Some(&b'/') {
        parsed.extend(&name[(i + 1).min(colon)..colon]);
        if parsed.last() != Some(&b'/') {
            return None;
        }
    }
    parsed.extend(&name[colon + 1..]);
    Some((parsed, overwrite))
}

impl HostFs {
    /// Device 8 as the folder `root`, starting in `start_in` (in it, or
    /// it), `program` for `LOAD":*"` to load.
    pub fn new(root: &Path, start_in: &Path, program: Option<PathBuf>) -> HostFs {
        let start_in = if start_in.starts_with(root) {
            start_in
        } else {
            root
        };
        let mut fs = HostFs {
            root: root.to_path_buf(),
            start_in: start_in.to_path_buf(),
            cwd: start_in.to_path_buf(),
            unit: 8,
            listening: false,
            talking: false,
            opening: false,
            channel: 0,
            command: Vec::new(),
            error: Vec::new(),
            error_at: 0,
            error_flag: false,
            channels: (0..16).map(|_| Channel::default()).collect(),
            listing: Vec::new(),
            listing_at: 0,
            program: program.clone(),
            given: program,
            active: false,
            used: false,
        };
        fs.set_error(0x73);
        fs
    }

    /// As it's reset with the X16: all closed, back where it started, its
    /// program to load again.
    pub fn reset(&mut self) {
        self.flush();
        for channel in &mut self.channels {
            *channel = Channel::default();
        }
        (self.listening, self.talking, self.opening) = (false, false, false);
        self.cwd = self.start_in.clone();
        self.program = self.given.clone();
        self.set_error(0x73);
    }

    /// The folder it's in now.
    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// What's been written to the files open saved, as the X16's stopped.
    pub fn flush(&mut self) {
        for channel in &mut self.channels {
            if let Some(open) = &mut channel.file
                && open.written
            {
                if let Err(e) = files::save(&open.path, &open.bytes) {
                    eprintln!("{}: not saved: {e}", open.path.display());
                }
                open.written = false;
            }
        }
    }

    fn set_error_text(&mut self, e: u8, text: &str) {
        self.set_status(e, text, 0);
    }

    /// The command channel's status, `e`, its text and its track, as
    /// CMDR-DOS says it: `01, FILES SCRATCHED,03,00`.
    fn set_status(&mut self, e: u8, text: &str, track: u8) {
        self.error = format!("{e:02x},{text},{track:02},00\r").into_bytes();
        self.error_at = 0;
        self.error_flag = !(e < 0x10 || e == 0x73);
    }

    fn set_error_at(&mut self, e: u8, track: u8) {
        self.set_status(e, error_text(e), track);
    }

    fn set_error(&mut self, e: u8) {
        self.set_error_text(e, error_text(e));
    }

    fn clear_error(&mut self) {
        self.set_error(0);
    }

    /// The first in the folder `at` that `pattern` matches, by name, as
    /// `want` has it: a file or a folder, or either.
    fn find(&self, at: &Path, pattern: &str, want: Want) -> Option<PathBuf> {
        let mut entries = files::list(at).ok()?;
        entries.sort();
        let wild_first = pattern.starts_with(['*', '?']);
        entries.into_iter().find(|entry| {
            let Some(name) = entry.file_name().map(|name| name.to_string_lossy()) else {
                return false;
            };
            if wild_first && name.starts_with('.') || !matches(pattern, &name) {
                return false;
            }
            match want {
                Want::Any => true,
                Want::File => !files::is_folder(entry),
                Want::Folder => files::is_folder(entry),
            }
        })
    }

    /// Where `name` is, from where it is now or, from `/`, from the root:
    /// each folder on its way by name, whatever the case, its last part
    /// too, or by `*` and `?`, as `want` has it; and whether it's there. If
    /// it isn't, and it's to be (`must_exist`), or it's wild, FILE NOT
    /// FOUND, as it is for a way out of the root.
    fn resolve(&mut self, name: &[u8], must_exist: bool, want: Want) -> Option<(PathBuf, bool)> {
        self.clear_error();
        let text = iso_text(name);
        let (mut at, rest) = match text.strip_prefix(['/', '\\']) {
            Some(rest) => (self.root.clone(), rest.to_string()),
            None => (self.cwd.clone(), text),
        };
        let parts: Vec<&str> = rest.split(['/', '\\']).collect();
        let (last, folders) = parts.split_last()?;
        for &part in folders
            .iter()
            .chain(matches!(*last, "" | "." | "..").then_some(last))
        {
            match part {
                "" | "." => {}
                ".." if at == self.root => {
                    self.set_error(0x62);
                    return None;
                }
                ".." => {
                    at.pop();
                }
                part => match self.find(&at, part, Want::Folder) {
                    Some(found) => at = found,
                    None => {
                        self.set_error(0x62);
                        return None;
                    }
                },
            }
        }
        if matches!(*last, "" | "." | "..") {
            return Some((at, true));
        }
        let wild = last.contains(['*', '?']);
        match self.find(&at, last, want) {
            Some(found) => Some((found, true)),
            None if wild || must_exist => {
                self.set_error(0x62);
                None
            }
            None => Some((at.join(last), false)),
        }
    }

    /// The folder it's in, as the directory's header names it: `/`, or
    /// from the root, 16 at most.
    fn cwd_name(&self) -> [u8; 16] {
        let mut shown = [b' '; 16];
        let inside = self.cwd.strip_prefix(&self.root).unwrap_or(Path::new(""));
        let name = if inside.as_os_str().is_empty() {
            "/".to_string()
        } else {
            let parts: Vec<String> = inside
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            format!("/{}", parts.join("/"))
        };
        for (place, byte) in shown.iter_mut().zip(shown_name(&name)) {
            *place = byte;
        }
        shown
    }

    /// The directory's start: its load address, and its header's line.
    fn header(&self) -> Vec<u8> {
        let mut data = vec![1, 8, 1, 1, 0, 0, 0x12, b'"'];
        data.extend(self.cwd_name());
        data.extend(b"\" HOST \0");
        data
    }

    fn footer(data: &mut Vec<u8>) {
        data.extend([1, 1, 255, 255]);
        data.extend(BLOCKS_FREE);
        data.extend([0, 0, 0]);
    }

    /// The directory, `spec` as it's asked for, as CMDR-DOS parses it:
    /// `$[=T|=L][0-9][/path/][:pattern][=P|=D]`, its entries, those of the
    /// kind asked for, matching the pattern, in the folder the path names
    /// (from where it is now, or from the root by `//`); with their times,
    /// or their sizes in K, M or G, and their attributes and length. None,
    /// and FILE NOT FOUND, if there's no such folder.
    fn directory(&mut self, spec: &[u8]) -> Option<Vec<u8>> {
        let (mut times, mut long) = (false, false);
        let mut rest = spec.get(1..).unwrap_or_default();
        if rest.first() == Some(&b'=') {
            match rest.get(1) {
                Some(b'T') => times = true,
                Some(b'L') => (times, long) = (true, true),
                _ => {}
            }
            if matches!(rest.get(1), Some(b'T' | b'L' | b'P')) {
                rest = &rest[2..];
            }
        }
        // Before the colon, its medium and path; after it, or all of it
        // with none, the pattern, and the kind after its `=`.
        let (path, name) = match rest.iter().position(|&c| c == b':') {
            Some(colon) => (&rest[..colon], &rest[colon + 1..]),
            None => (&rest[..0], rest),
        };
        let path = &path[path.iter().take_while(|c| c.is_ascii_digit()).count()..];
        // A path starts and ends with `/`, or it's not one.
        let path = match path {
            [b'/', inner @ .., b'/'] if !inner.is_empty() => inner,
            _ => &[],
        };
        let (wildcard, kind) = match name.iter().position(|&c| c == b'=') {
            Some(equals) => (&name[..equals], name.get(equals + 1).copied().unwrap_or(0)),
            None => (name, 0),
        };
        let kind = if matches!(kind, b'P' | b'D') { kind } else { 0 };
        let inside = if path.is_empty() {
            self.cwd.clone()
        } else {
            self.resolve(path, true, Want::Folder)?.0
        };
        let wildcard = iso_text(wildcard);
        let mut data = self.header();
        let mut entries: Vec<(String, Option<PathBuf>)> = Vec::new();
        if inside != self.root {
            entries.push((".".to_string(), None));
            entries.push(("..".to_string(), None));
        }
        let mut listed = files::list(&inside).unwrap_or_default();
        listed.sort();
        for path in listed {
            if let Some(name) = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
            {
                entries.push((name, Some(path)));
            }
        }
        for (name, path) in entries {
            let folder = path.as_deref().is_none_or(files::is_folder);
            match kind {
                b'D' if !folder => continue,
                b'P' if folder => continue,
                _ => {}
            }
            if !wildcard.is_empty() {
                if wildcard.starts_with(['*', '?']) && name.starts_with('.') {
                    continue;
                }
                if !matches(&wildcard, &name) {
                    continue;
                }
            }
            let size = match (&path, folder) {
                (Some(path), false) => files::size(path).unwrap_or(0),
                _ => 0,
            };
            data.extend([1, 1]);
            let blocks = if long {
                let (mut amount, mut unit) = (size.div_ceil(1024), b'K');
                for bigger in *b"MG" {
                    if amount > 0xFFFF {
                        (amount, unit) = (amount / 1024, bigger);
                    }
                }
                let amount = amount.min(0xFFFF);
                data.extend((amount as u16).to_le_bytes());
                data.extend([unit, b'B']);
                amount
            } else {
                let amount = size.div_ceil(256).min(0xFFFF);
                data.extend((amount as u16).to_le_bytes());
                amount
            };
            let spaces = match blocks {
                0..=9 => 3,
                10..=99 => 2,
                100..=999 => 1,
                _ => 0,
            };
            data.extend(std::iter::repeat_n(b' ', spaces));
            let shown = shown_name(&name);
            data.push(b'"');
            data.extend(&shown);
            data.push(b'"');
            data.extend(std::iter::repeat_n(
                b' ',
                16usize.saturating_sub(shown.len()),
            ));
            data.extend(if folder { b" DIR " } else { b" PRG " });
            if times
                && let Some(written) = path.as_deref().or(Some(&inside)).and_then(files::modified)
            {
                data.extend(Self::time(written).bytes());
            }
            if long {
                let mut attributes = if folder { 0x10 } else { 0x20 };
                if path
                    .as_deref()
                    .is_some_and(|path| files::read_only(path).unwrap_or(false))
                {
                    attributes |= 0x01;
                }
                data.extend(format!("{attributes:02X} {:08X} ", size.min(0xFFFF_FFFF)).bytes());
            }
            data.push(0);
        }
        Self::footer(&mut data);
        Some(data)
    }

    /// When a file was written, as its entry has it: ` 2026-11-27 09:30:00 `.
    #[cfg(not(target_arch = "wasm32"))]
    fn time(utc: i64) -> String {
        let at = crate::host::clock::local(utc);
        format!(
            " {:04}-{:02}-{:02} {:02}:{:02}:{:02} ",
            at.year, at.month, at.day, at.hour, at.minute, at.second
        )
    }

    #[cfg(target_arch = "wasm32")]
    fn time(utc: i64) -> String {
        let at = crate::host::clock::at(utc);
        format!(
            " {:04}-{:02}-{:02} {:02}:{:02}:{:02} ",
            at.year, at.month, at.day, at.hour, at.minute, at.second
        )
    }

    /// `$=C`: the folders it's in, from where it is to the root, `/`.
    fn cwd_listing(&self) -> Vec<u8> {
        let mut data = self.header();
        let inside = self.cwd.strip_prefix(&self.root).unwrap_or(Path::new(""));
        let mut names: Vec<String> = inside
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        names.reverse();
        names.push("/".to_string());
        for name in names {
            let shown = shown_name(&name);
            data.extend([1, 1, 0, 0, b' ', b' ', b' ', b'"']);
            data.extend(&shown);
            data.push(b'"');
            data.extend(std::iter::repeat_n(
                b' ',
                16usize.saturating_sub(shown.len()),
            ));
            data.extend(b" DIR\0");
        }
        Self::footer(&mut data);
        data
    }

    /// A command, as the command channel's given it.
    fn command(&mut self, command: &[u8]) {
        let Some(&first) = command.first() else {
            return;
        };
        let second = command.get(1).copied().unwrap_or(0);
        let rest = command.get(2..).unwrap_or(&[]);
        match (first, second) {
            (b'C', b'D') => return self.change_folder(rest),
            (b'C', b'P') => return self.set_error(0x02),
            (b'C', _) => return self.set_error(0x30),
            (b'I', _) => return self.clear_error(),
            (b'M', b'D') => return self.make_folder(rest),
            (b'M', _) => return self.set_error(0x31),
            (b'P', _) => {
                let at = |i: usize| command.get(i).copied().unwrap_or(0) as u32;
                let position = at(2) | at(3) << 8 | at(4) << 16 | at(5) << 24;
                return self.seek(second as usize, position);
            }
            (b'R', b'D') => return self.remove_folder(rest),
            (b'R', _) => return self.rename(command),
            (b'S', b'-') => {
                match rest.first() {
                    Some(b'8' | b'D') => self.unit = 8,
                    Some(b'9') => self.unit = 9,
                    _ => return self.set_error(0x31),
                }
                return self.clear_error();
            }
            (b'S', _) => return self.scratch(command),
            (b'T', _) => return self.tell(second as usize),
            (b'U', b'I') => return self.set_error(0x73),
            (b'U', b'0') if rest.first() == Some(&b'>') => {
                if let Some(&unit @ 8..=15) = rest.get(1) {
                    self.unit = unit;
                    return self.clear_error();
                }
            }
            _ => {}
        }
        self.set_error(0x30);
    }

    fn change_folder(&mut self, folder: &[u8]) {
        // CD:← is CD:..
        let folder = if folder == b":_" {
            b":..".as_slice()
        } else {
            folder
        };
        let Some((parsed, _)) = parse_name(folder, true) else {
            return self.set_error(0x32);
        };
        let Some((found, _)) = self.resolve(&parsed, true, Want::Folder) else {
            return;
        };
        if files::is_folder(&found) || found == self.root {
            self.cwd = found;
        } else {
            self.set_error(0x39);
        }
    }

    fn make_folder(&mut self, folder: &[u8]) {
        let Some((parsed, _)) = parse_name(folder, true) else {
            return self.set_error(0x32);
        };
        let Some((path, _)) = self.resolve(&parsed, false, Want::Folder) else {
            return;
        };
        if let Err(e) = files::make_folder(&path) {
            let e = match e.kind() {
                ErrorKind::AlreadyExists => 0x63,
                _ => write_error(&e, 0x62),
            };
            self.set_error(e);
        }
    }

    fn remove_folder(&mut self, folder: &[u8]) {
        let Some((parsed, _)) = parse_name(folder, true) else {
            return self.set_error(0x32);
        };
        let Some((path, _)) = self.resolve(&parsed, true, Want::Folder) else {
            return self.set_error(0x39);
        };
        if let Err(e) = files::remove_folder(&path) {
            let e = match e.kind() {
                ErrorKind::DirectoryNotEmpty | ErrorKind::PermissionDenied => 0x63,
                _ => write_error(&e, 0x62),
            };
            self.set_error(e);
        }
    }

    /// `R:NEW=OLD`, or RENAME's, all up to the colon left out.
    fn rename(&mut self, command: &[u8]) {
        let Some(colon) = command.iter().position(|&c| c == b':') else {
            return self.set_error(0x34);
        };
        let names = &command[colon + 1..];
        let Some(equals) = names.iter().position(|&c| c == b'=') else {
            return self.set_error(0x34);
        };
        let (new, old) = (&names[..equals], &names[equals + 1..]);
        let Some((from, _)) = self.resolve(old, true, Want::Any) else {
            return self.set_error(0x62);
        };
        let Some((to, there)) = self.resolve(new, false, Want::Any) else {
            return self.set_error(0x39);
        };
        if there {
            return self.set_error(0x63);
        }
        if let Err(e) = files::rename(&from, &to) {
            self.set_error(write_error(&e, 0x62));
        }
    }

    /// `S:NAME`, or SCRATCH's, as CMDR-DOS has it: names after the
    /// command's letters, a comma between, each `[medium][/path/]:name`;
    /// every file a wildcard matches; and how many, `01, FILES
    /// SCRATCHED,NN,00`, none found too. (x16emu takes one name, with no
    /// path, and says FILE NOT FOUND for none.)
    fn scratch(&mut self, command: &[u8]) {
        let start = command
            .iter()
            .position(|c| !c.is_ascii_alphabetic())
            .unwrap_or(command.len());
        let names = &command[start..];
        if names.is_empty() {
            return self.set_error(0x34);
        }
        let mut scratched = 0;
        for name in names.split(|&c| c == b',') {
            let Some((parsed, _)) = parse_name(name, false) else {
                return self.set_error(0x30);
            };
            if parsed.is_empty() {
                return self.set_error(0x34);
            }
            let wild = parsed.iter().any(|&c| c == b'*' || c == b'?');
            while let Some((path, true)) = self.resolve(&parsed, true, Want::File) {
                if let Err(e) = files::remove(&path) {
                    return self.set_error(write_error(&e, 0x62));
                }
                scratched += 1;
                if !wild {
                    break;
                }
            }
        }
        self.set_error_at(0x01, scratched);
    }

    fn seek(&mut self, channel: usize, position: u32) {
        if channel >= 15 {
            return self.set_error(0x30);
        }
        match &mut self.channels[channel].file {
            Some(open) => open.at = position as usize,
            None => self.set_error(0x70),
        }
    }

    fn tell(&mut self, channel: usize) {
        if channel >= 15 {
            return self.set_error(0x30);
        }
        match &self.channels[channel].file {
            Some(open) => {
                let text = format!("{:08X} {:08X}", open.at, open.bytes.len());
                self.set_error_text(0x07, &text);
            }
            None => self.set_error(0x70),
        }
    }

    /// The channel opened, its name and how it's to be, given: the
    /// command channel's a command; a read of `$` the directory; `:*` the
    /// program, the first time; the rest a file, read (channel 0, LOAD's),
    /// written (1, SAVE's), or as its `,R` `,W` `,A` `,M` says.
    fn open(&mut self, channel: usize) {
        if channel == 15 {
            let command = self.channels[15].name.clone();
            return self.command(&command);
        }
        let mut name = std::mem::take(&mut self.channels[channel].name);
        let (mut read, mut write, mut append) = (true, false, false);
        if let Some(comma) = name.iter().position(|&c| c == b',') {
            let rest = name[comma + 1..].to_vec();
            name.truncate(comma);
            if let Some(second) = rest.iter().position(|&c| c == b',') {
                match rest.get(second + 1) {
                    Some(b'A') => (read, write, append) = (false, true, true),
                    Some(b'W') => (read, write) = (false, true),
                    Some(b'M') => (read, write) = (true, true),
                    _ => {}
                }
            }
        }
        if channel <= 1 {
            (read, write) = (channel == 0, channel == 1);
        }
        let ch = &mut self.channels[channel];
        (ch.name, ch.read, ch.write, ch.file) = (name.clone(), read, write, None);
        if name.is_empty() {
            return self.set_error(0x34);
        }
        if !write && name[0] == b'$' {
            let listing = if name.starts_with(b"$=C") {
                Some(self.cwd_listing())
            } else {
                self.directory(&name)
            };
            self.listing_at = 0;
            match listing {
                Some(listing) => self.listing = listing,
                None => {
                    self.listing.clear();
                    self.channels[channel].read = false;
                }
            }
            return;
        }
        let path = if name == b":*"
            && let Some(program) = self.program.take()
        {
            program
        } else {
            let Some((parsed, overwrite)) = parse_name(&name, false) else {
                return self.set_error(0x32);
            };
            let Some((path, there)) = self.resolve(&parsed, false, Want::File) else {
                return;
            };
            if there && !overwrite && !append && !read {
                return self.set_error(0x63);
            }
            path
        };
        let opened = if write {
            let bytes = if read || append {
                files::read(&path).unwrap_or_default()
            } else {
                Vec::new()
            };
            files::save(&path, &bytes).map(|_| bytes)
        } else if files::is_folder(&path) {
            Err(ErrorKind::NotFound.into())
        } else {
            files::read(&path)
        };
        match opened {
            Ok(bytes) => {
                let at = if append { bytes.len() } else { 0 };
                self.channels[channel].file = Some(Open {
                    path,
                    bytes,
                    at,
                    written: false,
                });
                self.clear_error();
            }
            Err(e) if write => self.set_error(write_error(&e, 0x62)),
            Err(_) => self.set_error(0x62),
        }
    }

    fn close(&mut self, channel: usize) {
        let ch = std::mem::take(&mut self.channels[channel]);
        if let Some(open) = ch.file
            && open.written
            && let Err(e) = files::save(&open.path, &open.bytes)
        {
            eprintln!("{}: not saved: {e}", open.path.display());
            self.set_error(write_error(&e, 0x25));
        }
    }

    /// LISTEN: the unit's, if it's this one's.
    pub fn listen(&mut self, a: u8) -> Done {
        if a & 0x1F != self.unit {
            return Done::NotOurs;
        }
        self.listening = true;
        self.active = true;
        self.used = true;
        Done::Status(None)
    }

    pub fn talk(&mut self, a: u8) -> Done {
        if a & 0x1F != self.unit {
            return Done::NotOurs;
        }
        self.talking = true;
        self.active = true;
        self.used = true;
        Done::Status(None)
    }

    /// SECOND, LISTEN's secondary address: a channel's data, closing it,
    /// or opening it, its name to come.
    pub fn second(&mut self, a: u8) -> Done {
        if !self.listening {
            return Done::NotOurs;
        }
        self.channel = (a & 0x0F) as usize;
        self.opening = false;
        match a & 0xF0 {
            0xE0 => self.close(self.channel),
            0xF0 => {
                self.opening = true;
                self.channels[self.channel].name.clear();
            }
            _ => {}
        }
        Done::Status((self.channel == 15).then_some(0))
    }

    /// TKSA, TALK's.
    pub fn tksa(&mut self, a: u8) -> Done {
        if !self.talking {
            return Done::NotOurs;
        }
        self.channel = (a & 0x0F) as usize;
        Done::Status(None)
    }

    /// ACPTR: the channel's next byte, and its STATUS: EOI ($40) with the
    /// last, its file closed then; $42 with none.
    pub fn acptr(&mut self) -> (Done, u8) {
        if !self.talking {
            return (Done::NotOurs, 0);
        }
        self.used = true;
        let channel = self.channel;
        if channel == 15 {
            let byte = self.error.get(self.error_at).copied().unwrap_or(0);
            self.error_at += 1;
            if self.error_at >= self.error.len() {
                self.clear_error();
                return (Done::Status(Some(0x40)), byte);
            }
            return (Done::Status(Some(0)), byte);
        }
        let ch = &mut self.channels[channel];
        if !ch.read {
            return (Done::Status(Some(0x42)), 0);
        }
        if ch.name.first() == Some(&b'$') && ch.file.is_none() {
            let byte = self.listing.get(self.listing_at).copied().unwrap_or(0);
            self.listing_at += 1;
            let status = if self.listing_at >= self.listing.len() {
                0x40
            } else {
                0
            };
            return (Done::Status(Some(status)), byte);
        }
        let Some(open) = &mut ch.file else {
            return (Done::Status(Some(0x42)), 0);
        };
        let Some(&byte) = open.bytes.get(open.at) else {
            return (Done::Status(Some(0x42)), 0);
        };
        open.at += 1;
        if open.at >= open.bytes.len() {
            ch.read = false;
            self.close(channel);
            return (Done::Status(Some(0x40)), byte);
        }
        (Done::Status(Some(0)), byte)
    }

    /// CIOUT: a byte to the channel: of its name, as it's opened; of a
    /// command; of its file.
    pub fn ciout(&mut self, a: u8) -> Done {
        if !self.listening {
            return Done::NotOurs;
        }
        self.used = true;
        let channel = self.channel;
        if self.opening {
            let name = &mut self.channels[channel].name;
            if name.len() < NAME_MOST {
                name.push(a);
            }
            return Done::Status(Some(0));
        }
        if channel == 15 {
            // P and T take bytes as they are: their CR's no end.
            let binary = matches!(self.command.first(), Some(b'P' | b'T'));
            if a == 13 && !binary {
                let command = std::mem::take(&mut self.command);
                self.command(&command);
            } else if self.command.len() < 255 {
                self.command.push(a);
            }
            return Done::Status(Some(0));
        }
        let ch = &mut self.channels[channel];
        match (&mut ch.file, ch.write) {
            (Some(open), true) => {
                if open.bytes.len() < open.at {
                    open.bytes.resize(open.at, 0);
                }
                if open.at < open.bytes.len() {
                    open.bytes[open.at] = a;
                } else {
                    open.bytes.push(a);
                }
                open.at += 1;
                open.written = true;
                Done::Status(Some(0))
            }
            _ => Done::Status(Some(2)),
        }
    }

    pub fn untalk(&mut self) -> Done {
        if !self.talking {
            return Done::NotOurs;
        }
        self.talking = false;
        self.active = false;
        Done::Status(None)
    }

    /// UNLISTEN: a channel's name given, it's opened; a command, it's done.
    pub fn unlisten(&mut self) -> Done {
        if !self.listening {
            return Done::NotOurs;
        }
        self.listening = false;
        self.active = false;
        if self.opening {
            self.opening = false;
            self.open(self.channel);
        } else if self.channel == 15 {
            let command = std::mem::take(&mut self.command);
            self.command(&command);
        }
        Done::Status(None)
    }

    /// Whether the channel talking has a file to read in a block.
    fn readable(&self) -> bool {
        let ch = &self.channels[self.channel];
        self.channel != 15 && ch.read && ch.name.first() != Some(&b'$') && ch.file.is_some()
    }

    /// MACPTR: up to `count` bytes (0, 256) of the file read into memory at
    /// `addr`, on through the RAM banks past `$BFFF`, or all to `addr`
    /// (`stream`); how many.
    pub fn macptr(
        &mut self,
        memory: &mut dyn Memory,
        mut addr: u16,
        count: u8,
        stream: bool,
    ) -> (Done, u16) {
        if !self.talking {
            return (Done::NotOurs, 0);
        }
        if !self.readable() {
            return (Done::Unsupported, 0);
        }
        self.used = true;
        let count = if count == 0 { 256 } else { count as usize };
        let mut bank = memory.read(0x0000);
        let channel = self.channel;
        let open = self.channels[channel].file.as_mut().unwrap();
        let mut read = 0;
        let mut status = 0;
        while read < count {
            let Some(&byte) = open.bytes.get(open.at) else {
                status = 0x42;
                break;
            };
            open.at += 1;
            memory.write(addr, byte);
            read += 1;
            if !stream {
                addr = addr.wrapping_add(1);
                if addr == 0xC000 {
                    addr = 0xA000;
                    bank = bank.wrapping_add(1);
                    memory.write(0x0000, bank);
                }
            }
            if open.at >= open.bytes.len() {
                status = 0x40;
                break;
            }
        }
        if status == 0x40 {
            self.channels[channel].read = false;
            self.close(channel);
        }
        (Done::Status(Some(status)), read as u16)
    }

    /// MCIOUT: up to `count` bytes (0, 256) from memory at `addr` written to
    /// the file, as MACPTR reads them; how many.
    pub fn mciout(
        &mut self,
        memory: &mut dyn Memory,
        mut addr: u16,
        count: u8,
        stream: bool,
    ) -> (Done, u16) {
        if !self.listening {
            return (Done::NotOurs, 0);
        }
        let ch = &self.channels[self.channel];
        if ch.file.is_none() || !ch.write {
            return (Done::Unsupported, 0);
        }
        let count = if count == 0 { 256 } else { count as usize };
        let mut bank = memory.read(0x0000);
        let mut written = 0;
        let mut done = Done::Status(Some(0));
        while written < count {
            let byte = memory.read(addr);
            written += 1;
            if !stream {
                addr = addr.wrapping_add(1);
                if addr == 0xC000 {
                    addr = 0xA000;
                    bank = bank.wrapping_add(1);
                    memory.write(0x0000, bank);
                }
            }
            done = self.ciout(byte);
            if done != Done::Status(Some(0)) {
                break;
            }
        }
        (done, written as u16)
    }
}
