//! A cartridge in the X16's slot: in the banks from 32 to 255, 16K each at
//! `$C000` as `$01` picks them, ROM, RAM, or RAM kept by a battery (NVRAM),
//! as x16emu has one (cartridge.c, BSD-2): from its .crt file, or from an
//! image of its banks from 32 (x16emu's -cartbin). The KERNAL, as it starts,
//! looks for "CX16" at `$C000` of bank 32, and with it there, runs the
//! cartridge from `$C004`.
//!
//! A .crt file: a header of 480 bytes, "CX16 CARTRIDGE" and CR LF, its
//! version, "01.00" (padded with spaces to 16), its description, author,
//! copyright and program's version (each 32 bytes, padded with spaces), 96
//! bytes kept for later, and a byte for each of the 224 banks, its kind;
//! then 16K for each bank whose kind has its bytes in the file, in order.
//!
//! What its NVRAM holds is kept as x16emu keeps it, its NVRAM banks one
//! after another; and put back in all of them, its uninitialized NVRAM's
//! too, as a battery keeps it (x16emu reads back only the initialized
//! NVRAM's).

use serde::{Deserialize, Serialize};

/// The banks a cartridge has, from bank 32, each 16K.
pub const BANKS: usize = 224;
pub const FIRST_BANK: usize = 32;
pub const BANK_SIZE: usize = 0x4000;
const MAGIC: &[u8; 16] = b"CX16 CARTRIDGE\r\n";
const VERSION: &[u8; 16] = b"01.00           ";
/// Where the header's bank kinds start, after its text, and its length.
const KINDS_AT: usize = 256;
const HEADER: usize = KINDS_AT + BANKS;
/// Where its description is, and how long.
const DESCRIPTION: std::ops::Range<usize> = 32..64;

/// What's in a bank, as the .crt file has it: its kind's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Nothing: as x16emu has it, it reads 0.
    None,
    Rom,
    /// RAM as it's turned on: 0s, here, as the X16's own RAM is.
    Ram,
    /// RAM with what the file has in it to start with.
    LoadedRam,
    Nvram,
    LoadedNvram,
}

impl Kind {
    /// The kind numbered `number`; one x16emu doesn't know, nothing, as it
    /// has it.
    fn numbered(number: u8) -> Kind {
        match number {
            1 => Kind::Rom,
            2 => Kind::Ram,
            3 => Kind::LoadedRam,
            4 => Kind::Nvram,
            5 => Kind::LoadedNvram,
            _ => Kind::None,
        }
    }

    /// Whether its bytes are in the file.
    fn in_file(self) -> bool {
        matches!(self, Kind::Rom | Kind::LoadedRam | Kind::LoadedNvram)
    }

    fn kept(self) -> bool {
        matches!(self, Kind::Nvram | Kind::LoadedNvram)
    }
}

/// Where a bank's bytes are: in its ROM's, or its RAM's, from there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    None,
    Rom(usize),
    Ram(usize),
}

/// In a save state, its banks' kinds and its RAM: its ROM's the host's.
#[derive(Serialize, Deserialize)]
pub struct Cartridge {
    kinds: Vec<Kind>,
    /// Its RAM's banks, its NVRAM's among them, one after another.
    ram: Vec<u8>,
    /// Its NVRAM written since it was last kept.
    #[serde(skip)]
    pub nvram_written: bool,
    #[serde(skip)]
    rom: Vec<u8>,
    #[serde(skip)]
    places: Vec<Place>,
    /// Its file's CRC, what it is.
    #[serde(skip)]
    pub crc: u32,
    #[serde(skip)]
    pub description: String,
}

impl Cartridge {
    /// The cartridge whose banks are `kinds`, their bytes, those in the
    /// file, from `data`, in order; the rest 0s.
    fn of(kinds: Vec<Kind>, mut data: &[u8], crc: u32) -> Result<Cartridge, String> {
        let (mut rom, mut ram) = (Vec::new(), Vec::new());
        let mut places = Vec::with_capacity(BANKS);
        for (bank, &kind) in kinds.iter().enumerate() {
            let bytes: &[u8] = if kind.in_file() {
                let Some((bytes, rest)) = data.split_at_checked(BANK_SIZE) else {
                    return Err(format!("cut short at bank {}", bank + FIRST_BANK));
                };
                data = rest;
                bytes
            } else {
                &[0; BANK_SIZE]
            };
            places.push(match kind {
                Kind::None => Place::None,
                Kind::Rom => {
                    rom.extend_from_slice(bytes);
                    Place::Rom(rom.len() - BANK_SIZE)
                }
                _ => {
                    ram.extend_from_slice(bytes);
                    Place::Ram(ram.len() - BANK_SIZE)
                }
            });
        }
        Ok(Cartridge {
            kinds,
            ram,
            nvram_written: false,
            rom,
            places,
            crc,
            description: String::new(),
        })
    }

    /// The cartridge a .crt file's `bytes` are.
    pub fn from_crt(bytes: &[u8]) -> Result<Cartridge, String> {
        if bytes.len() < HEADER || bytes[..16] != *MAGIC {
            return Err("not an X16 cartridge (.crt) file".to_string());
        }
        if bytes[16..32] != *VERSION {
            return Err(format!(
                "a cartridge file of version {}, not 01.00",
                String::from_utf8_lossy(&bytes[16..32]).trim()
            ));
        }
        let kinds = bytes[KINDS_AT..HEADER]
            .iter()
            .map(|&number| Kind::numbered(number))
            .collect();
        let crc = crate::host::zip::crc32(bytes);
        let mut cartridge = Cartridge::of(kinds, &bytes[HEADER..], crc)?;
        cartridge.description = String::from_utf8_lossy(&bytes[DESCRIPTION])
            .trim_end_matches([' ', '\0'])
            .to_string();
        Ok(cartridge)
    }

    /// The cartridge an image of its banks from 32 is, as x16emu's -cartbin
    /// makes it: those banks RAM with the image in it, the last filled
    /// with 0s; the rest to 255 RAM too.
    pub fn from_image(bytes: &[u8]) -> Result<Cartridge, String> {
        if bytes.is_empty() || bytes.len() > BANKS * BANK_SIZE {
            return Err(format!(
                "a cartridge image of {} bytes: it's to be 1 to {}K",
                bytes.len(),
                BANKS * BANK_SIZE / 1024
            ));
        }
        let loaded = bytes.len().div_ceil(BANK_SIZE);
        let mut data = bytes.to_vec();
        data.resize(loaded * BANK_SIZE, 0);
        let kinds = (0..BANKS)
            .map(|bank| {
                if bank < loaded {
                    Kind::LoadedRam
                } else {
                    Kind::Ram
                }
            })
            .collect();
        Cartridge::of(kinds, &data, crate::host::zip::crc32(bytes))
    }

    /// The cartridge a file's `bytes` are: a .crt's, if they start as one
    /// does, or if it's `named` one; else an image of its banks.
    pub fn from_file(bytes: &[u8], named_crt: bool) -> Result<Cartridge, String> {
        if named_crt || bytes.starts_with(MAGIC) {
            Cartridge::from_crt(bytes)
        } else {
            Cartridge::from_image(bytes)
        }
    }

    /// What's at `addr`, `$C000` to `$FFFF`, in `bank`, 32 to 255.
    pub fn read(&self, bank: u8, addr: u16) -> u8 {
        let at = addr as usize - 0xC000;
        match self.places[bank as usize - FIRST_BANK] {
            Place::None => 0,
            Place::Rom(from) => self.rom[from + at],
            Place::Ram(from) => self.ram[from + at],
        }
    }

    /// `value` written at `addr` in `bank`: kept in its RAM's, its NVRAM's;
    /// in its ROM's or in none, not.
    pub fn write(&mut self, bank: u8, addr: u16, value: u8) {
        let bank = bank as usize - FIRST_BANK;
        if let Place::Ram(from) = self.places[bank] {
            self.ram[from + addr as usize - 0xC000] = value;
            self.nvram_written |= self.kinds[bank].kept();
        }
    }

    /// Whether it has NVRAM, to keep.
    pub fn has_nvram(&self) -> bool {
        self.kinds.iter().any(|kind| kind.kept())
    }

    /// Its NVRAM's banks' bytes, one after another, as x16emu's .nvram has
    /// them.
    pub fn nvram(&self) -> Vec<u8> {
        let mut kept = Vec::new();
        for (bank, kind) in self.kinds.iter().enumerate() {
            if let (true, Place::Ram(from)) = (kind.kept(), self.places[bank]) {
                kept.extend_from_slice(&self.ram[from..from + BANK_SIZE]);
            }
        }
        kept
    }

    /// Its NVRAM as it was kept, `saved`: as much of it as there is.
    pub fn restore_nvram(&mut self, mut saved: &[u8]) {
        for (bank, kind) in self.kinds.iter().enumerate() {
            if saved.is_empty() {
                break;
            }
            if let (true, Place::Ram(from)) = (kind.kept(), self.places[bank]) {
                let len = saved.len().min(BANK_SIZE);
                self.ram[from..from + len].copy_from_slice(&saved[..len]);
                saved = &saved[len..];
            }
        }
    }

    /// Its ROM's and what it is, from the one `running`, as a save state
    /// leaves them out.
    pub fn keep(&mut self, running: &mut Cartridge) {
        self.rom = std::mem::take(&mut running.rom);
        self.places = std::mem::take(&mut running.places);
        self.crc = running.crc;
        self.description = std::mem::take(&mut running.description);
    }

    /// Its banks' kinds, from 32.
    pub fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    /// How much ROM it has.
    pub fn rom_size(&self) -> usize {
        self.rom.len()
    }
}
