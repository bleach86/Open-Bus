//! Sachen's 8259C, mapper 139, as Mesen has it, and the nesdev wiki's
//! "Sachen 8259": eight registers of 3 bits, picked by a write to $4100
//! and written at $4101 (the address masked with $C101, so over and over
//! to $7FFF).
//!
//! 5, the 32K at $8000. 0 to 3, the 2K banks of CHR at $0000, $0800, $1000
//! and $1800, 4 their outer 3 bits above them; each's an 8K block, its
//! bank's quarter of it the bank's own (PPU A11 and A12 through as they
//! are). 7: bit 0, "simple" mode, every bank by register 0 and the
//! nametables vertical; bits 1 and 2, the nametables, vertical,
//! horizontal, the first page and then the second three times, or one
//! screen (the first).

use super::cartridge::Mirroring;
use serde::{Deserialize, Serialize};

/// Its registers, and which is picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sachen8259 {
    select: u8,
    regs: [u8; 8],
}

impl Sachen8259 {
    /// A write to `addr`, $4100 to $7FFF: the nametables, if they're
    /// written and not the first page then the second's.
    pub fn write(&mut self, addr: u16, value: u8) -> Option<Mirroring> {
        match addr & 0xC101 {
            0x4100 => self.select = value & 7,
            0x4101 => {
                self.regs[self.select as usize] = value & 7;
                if self.select == 7 {
                    return match (self.simple(), (value >> 1) & 3) {
                        (true, _) | (_, 0) => Some(Mirroring::Vertical),
                        (_, 1) => Some(Mirroring::Horizontal),
                        (_, 2) => None,
                        _ => Some(Mirroring::SingleLower),
                    };
                }
            }
            _ => {}
        }
        None
    }

    fn simple(&self) -> bool {
        self.regs[7] & 1 != 0
    }

    /// The 1K page nametable address `addr` is, if it's the first page
    /// then the second three times.
    pub fn table(&self, addr: u16) -> Option<usize> {
        if self.simple() || (self.regs[7] >> 1) & 3 != 2 {
            return None;
        }
        Some(((addr as usize >> 10) & 3).min(1))
    }

    /// Its 32K bank.
    pub fn prg_bank(&self) -> usize {
        self.regs[5] as usize
    }

    /// Which 2K of its CHR `addr` is in.
    pub fn chr_bank(&self, addr: u16) -> usize {
        let slot = (addr as usize >> 11) & 3;
        let bank = self.regs[if self.simple() { 0 } else { slot }] as usize;
        ((self.regs[4] as usize) << 3 | bank) << 2 | slot
    }
}
