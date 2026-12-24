//! The Commander X16: a WDC 65C02 at 8 MHz, 40K of RAM and 512K more in
//! 8K banks (or up to 2M, as a board's fitted, x16emu's -ram), 32 banks of
//! ROM, two 6522 VIAs, VERA's video, and an SMC on
//! I2C with its keyboard; as its Programmer's Reference has it, and the X16
//! emulator (x16emu, BSD-2) does.
//!
//! Its memory map:
//!
//! | `$0000-$9EFF` | RAM; `$00` the RAM bank, `$01` the ROM bank |
//! | `$9F00-$9F0F` | VIA 1: I2C, the SNES controllers, the IEC bus |
//! | `$9F10-$9F1F` | VIA 2: the user port, nothing on it            |
//! | `$9F20-$9F3F` | VERA                                           |
//! | `$9F40-$9F41` | the YM2151                                     |
//! | `$9F60-$9FFF` | the expansion cards': at `$9FE0`, the network card |
//! | `$A000-$BFFF` | RAM, its bank of 64 (to 256, with 2M)          |
//! | `$C000-$FFFF` | ROM, its bank of 32; 32 and up a cartridge's   |
//!
//! VIA 1's port A: PA0 and PA1 I2C's SDA and SCL, open drain as the
//! KERNAL has them, a pin let go by setting it an input; PA2 and PA3 the
//! SNES controllers' latch and clock, PA7 to PA4 their data, controller 1
//! to 4. Its port B: PB3 to PB5 the IEC bus's ATN, CLK and DATA out, each
//! pulling its line low, and PB6 and PB7 CLK and DATA in, as the lines
//! are: nothing's on it, so as the X16 has them.
//!
//! The YM2151 (`chips::ym2151`), clocked at 3.58 MHz: its address at
//! `$9F40`, its data at `$9F41`, its status read there; its IRQ the CPU's,
//! as the KERNAL has it (x16emu's only with -ymirq); reset with the rest.
//! It's on the bus at 2 MHz, as the cards from `$9FA0` are: each access
//! takes 3 cycles more. Its sound's mixed as x16emu has it: VERA's twice,
//! the YM's once, through its limiter, which turns it down at once as it
//! would go past full, and up again over 2/3 of a second; at the volume of
//! the other machines here. What isn't anything reads as the bus was left,
//! the address's high byte.
//!
//! The CPU's VPB, low as it reads a vector, sets the ROM bank the board
//! has in to 0, `$01` read back as it was, as R49's notes have it ("sets
//! the hardware ROM bank to 0 immediately before reading a ROM vector. The
//! previous ROM bank will still be in zp `$01` upon interrupt handler
//! entry"): the KERNAL's handlers saving `$01` and writing it back, bank 0
//! in till then. The 65C816's handler counts on it, jumping straight into
//! bank 0's ROM.
//!
//! Its keyboard's keys are the host's, each pressed and let go, by its
//! place; what's pasted is typed as its keys (`keyboard`); its SNES
//! controllers 1 and 2 are the host's gamepads, their A and B the SNES's.
//! Its mouse is the host's pointer: how far it's moved over the picture
//! each frame, a dot a dot, and its buttons, sent as the mouse's packets.
//! The SMC asked to reset it, it resets; to power off, it's held in reset
//! till its Reset button. Its SD card's an image of one (`sd_card`), if
//! it's given, or roms/x16/sdcard.img, if that's there; its light's the
//! SMC's activity light, or the card being read or written. Its clock's
//! the host's time as it's turned on, kept by its battery since; its
//! clock's RAM is kept where saves are (`saves::machine`), read as it's run
//! and saved as it's written; or, from before, read from
//! roms/x16/nvram.bin.
//!
//! In its expansion slot, TexElec's Serial & ESP32 Network Card
//! (`network_card`), its UARTs at `$9FE0` and `$9FE8`, and on the first a
//! WiFi modem, Zimodem's, for terminal programs to go online with; its
//! phone book kept with the clock's RAM, as `zphonebook.txt`. It's not in
//! a save state: its connection's the host's, and its UARTs as the
//! program running has them set.

#[cfg(test)]
mod tests {
    mod card;
    mod cartridge;
    mod cpu816;
    mod game;
    mod host_fs;
    mod i2c;
    mod machine;
    mod network_card;
    mod sd_card;
    mod vera;
    mod vera_audio;
    mod vera_fx;
}

pub mod card;
pub mod cartridge;
pub mod game;
pub mod host_fs;
pub mod i2c;
pub mod keyboard;
pub mod network_card;
pub mod sd_card;
pub mod vera;
pub mod vera_audio;
pub mod vera_fx;

use crate::chips::via6522::Via6522;
use crate::chips::ym2151::Ym2151;
#[cfg(not(target_arch = "wasm32"))]
use crate::cpu::Chip;
use crate::cpu::Cpu;
use crate::cpu::bus::{Bus, Registers};
use crate::cpu::mos6502::{Mos6502, Variant};
#[cfg(not(target_arch = "wasm32"))]
use crate::cpu::w65c816::W65C816;
use crate::host::clock;
use crate::host::controls::System;
use crate::host::display::{Gamepad, Key, Pointer, Scancode};
use crate::host::files;
use crate::host::machine::{Input, Machine, Picture};
#[cfg(not(target_arch = "wasm32"))]
use crate::host::run::Host;
#[cfg(not(target_arch = "wasm32"))]
use crate::host::save_state;
#[cfg(not(target_arch = "wasm32"))]
use crate::host::saves;
use crate::host::sound::Sampler;
#[cfg(not(target_arch = "wasm32"))]
use crate::host::window::Window;
use crate::host::zip::crc32;
use cartridge::Cartridge;
use host_fs::{Done, HostFs};
use i2c::{Asked, I2c};
use network_card::NetworkCard;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use vera::{HEIGHT, Vera, WIDTH};

pub const CLOCK_HZ: u32 = 8_000_000;
/// A frame's CPU cycles: VERA's 525 lines, 59.52 frames a second.
pub const FRAME_CYCLES: u32 = vera::LINE_CYCLES * vera::LINES as u32;
/// The YM2151's.
const YM_CLOCK_HZ: u32 = 3_579_545;
/// Its sound, full, as loud as the other machines' here.
const VOLUME: f32 = 0.7;

/// Where its ROM is, unless it's said: roms/x16/rom.bin, or a release's
/// folder's in roms/x16/, the last by name.
pub const ROM_FOLDER: &str = "roms/x16";
/// The RTC's 64 bytes of RAM, kept by its battery, as they're kept here.
pub const NVRAM_FILE: &str = "roms/x16/nvram.bin";
/// Its name where saves are kept apart, as they are, but in the tests.
pub const NVRAM_SAVE: &str = "nvram.bin";
/// The network card's modem's phone book, as the ESP32's flash keeps it:
/// with saves, or, with none kept apart, here.
pub const PHONE_BOOK_FILE: &str = "roms/x16/zphonebook.txt";
pub const PHONE_BOOK_SAVE: &str = "zphonebook.txt";
/// Device 8 with no game, BASIC's and a cartridge's: a folder with the
/// X16's saves, its name.
pub const BASIC_FOLDER: &str = "BASIC";

/// The KERNAL's keyboard buffer, KEYD, in RAM bank 0, and NDX, how many
/// it holds, as they've been since R41, and as x16emu has them.
const KEYD: usize = 0xA800 - 0xA000;
const KEYD_SIZE: usize = 10;
const NDX: usize = 0xA80A - 0xA000;
/// The KERNAL's screen editor's mode (R49's): bit 6, ISO's character set,
/// its screen codes ISO-8859's, not PETSCII's. A program with a font of its
/// own may have them so without it (ROMTERM).
const MODE: usize = 0x0372;
const ISO: u8 = 0x40;
const RAM_TOP: usize = 0x9F00;
const BANK: usize = 0x2000;
const RAM_BANKS: usize = 64;
/// The most it's fitted with: 2M, 256 banks, all `$00` can pick.
pub const RAM_KB_MOST: u32 = 2048;
const ROM_BANK: usize = 0x4000;
const ROM_BANKS: usize = 32;
/// Cycles more for an access at 2 MHz.
const SLOW: u32 = 3;
/// An NMI pulled for as long as this.
const NMI_CYCLES: u8 = 8;

/// VIA 1's port A pins.
const SDA: u8 = 0x01;
const SCL: u8 = 0x02;
const LATCH: u8 = 0x04;
const CLOCK: u8 = 0x08;
/// Its port B's: the IEC bus's CLK and DATA out, and in.
const CLK_OUT: u8 = 0x10;
const DATA_OUT: u8 = 0x20;
const CLK_IN: u8 = 0x40;
const DATA_IN: u8 = 0x80;

/// A SNES controller: its buttons' shift register, loaded as the latch is
/// high and shifted as the clock rises, each bit low for a button held;
/// what it's putting out.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Snes {
    shifting: u16,
    data: bool,
}

impl Snes {
    /// Its buttons, as its shift register's loaded: B, Y, Select, Start,
    /// up, down, left, right, A, X, L, R, each 0 if held; then 4 1s.
    fn buttons(pad: Gamepad) -> u16 {
        let held = [
            pad.b, pad.y, pad.select, pad.start, pad.up, pad.down, pad.left, pad.right, pad.a,
            pad.x, pad.l, pad.r,
        ];
        let held = held
            .iter()
            .enumerate()
            .fold(0u16, |bits, (n, &on)| bits | (on as u16) << n);
        !held & 0x0FFF | 0xF000
    }

    /// Its next bit out: the shift register's first, as the rest move on
    /// (0s after them).
    fn shift(&mut self) {
        self.data = self.shifting & 1 != 0;
        self.shifting >>= 1;
    }
}

/// In a save state, all but what's the host's, and its ROM.
#[derive(Serialize, Deserialize)]
pub struct X16 {
    /// Its RAM to `$9EFF` (`$00` and `$01` its bank registers), and its
    /// banks'.
    pub ram: Vec<u8>,
    pub banked: Vec<u8>,
    pub vias: [Via6522; 2],
    pub vera: Vera,
    pub i2c: I2c,
    pads: [Snes; 2],
    /// The SNES latch and clock as they were.
    latch: bool,
    clock: bool,
    ym: Ym2151,
    /// The network card, in its expansion slot.
    #[serde(skip)]
    pub network: NetworkCard,
    /// The YM2151's clock, in 8ths of a microsecond: its next tick due as
    /// this passes the CPU's.
    ym_clock: u32,
    /// The cycles gone by since VERA, the YM2151 and the sound were brought
    /// up to date, and those until one of them's next due
    /// to do something: run all at once, as they come due, or as the CPU
    /// reaches them, not a cycle at a time.
    #[serde(skip)]
    gone: u32,
    #[serde(skip)]
    until: u32,
    nmi: u8,
    /// The ROM bank the board has in: `$01` as it was last written, or 0
    /// from a vector pulled (VPB) till it's written again.
    rom_bank: u8,
    /// Reset, as the SMC's been asked, at the next cycle; powered off.
    resetting: bool,
    powered_off: bool,
    /// Cycles besides those ticked, for slow accesses.
    stolen: u32,
    /// The cartridge in its slot, if there's one: its RAM's in a state.
    pub cartridge: Option<Cartridge>,
    /// Where its cartridge's NVRAM is kept, if it has any.
    #[serde(skip)]
    cartridge_file: Option<PathBuf>,
    /// Device 8, a folder of the host's, if it is (`host_fs`), and where
    /// the KERNAL keeps its STATUS and CMDR-DOS's flags; its program, to
    /// be loaded and run at BASIC's first prompt, and again after a reset.
    #[serde(skip)]
    pub host_fs: Option<HostFs>,
    #[serde(skip)]
    kernal_status: Option<u16>,
    #[serde(skip)]
    dos_flags: Option<u16>,
    #[serde(skip)]
    starting: bool,
    #[serde(skip)]
    has_program: bool,
    #[serde(skip)]
    rom: Vec<u8>,
    /// The keys typed, waiting for room in the SMC.
    #[serde(skip)]
    typing: VecDeque<u8>,
    /// What's pasted, waiting for room in the KERNAL's keyboard buffer:
    /// each character in PETSCII and in ISO-8859-15, the one put in the
    /// one the KERNAL's in as it's put there.
    #[serde(skip)]
    pasting: VecDeque<(Option<u8>, Option<u8>)>,
    #[serde(skip)]
    gamepads: [Gamepad; 2],
    #[serde(skip)]
    mouse: Mouse,
    #[serde(skip)]
    reset_held: bool,
    /// Where its clock's RAM is kept, if it is.
    #[serde(skip)]
    nvram_file: Option<PathBuf>,
    #[serde(skip)]
    pub name: String,
    #[serde(skip)]
    rom_crc: u32,
    #[serde(skip)]
    samples: Vec<f32>,
    /// Its sound sampled, once it's on: VERA's and the YM's as they've
    /// sounded, and for how many cycles, sampled as they change, a held
    /// level taken all at once; the limiter's gain on it.
    #[serde(skip)]
    sampler: Option<Sampler<2>>,
    #[serde(skip)]
    sounding: ((i32, i32), (i16, i16)),
    #[serde(skip)]
    sounded: u32,
    #[serde(skip)]
    limiter: f32,
}

/// The host's pointer as the mouse has it: where it was, as far as its
/// moves have been sent, over the picture; its buttons as last sent.
#[derive(Clone, Copy, Debug, Default)]
struct Mouse {
    at: Option<(f32, f32)>,
    buttons: u8,
}

impl X16 {
    /// One turned on with `rom`, its banks from 0, up to 32 of 16K; past
    /// it, flash as it's erased.
    pub fn new(rom: &[u8]) -> Result<X16, String> {
        if rom.is_empty() || rom.len() > ROM_BANKS * ROM_BANK {
            return Err(format!(
                "a ROM of {} bytes: it's to be 512K at most",
                rom.len()
            ));
        }
        let mut flash = vec![0xFF; ROM_BANKS * ROM_BANK];
        flash[..rom.len()].copy_from_slice(rom);
        let mut x16 = X16 {
            ram: vec![0; RAM_TOP],
            banked: vec![0; RAM_BANKS * BANK],
            vias: [Via6522::new(), Via6522::new()],
            vera: Vera::new(),
            i2c: I2c::new(),
            pads: [Snes::default(); 2],
            latch: false,
            clock: false,
            ym: Ym2151::new(),
            network: NetworkCard::new(CLOCK_HZ),
            ym_clock: 0,
            gone: 0,
            until: 0,
            nmi: 0,
            rom_bank: 0,
            resetting: false,
            powered_off: false,
            stolen: 0,
            cartridge: None,
            cartridge_file: None,
            host_fs: None,
            kernal_status: None,
            dos_flags: None,
            starting: false,
            has_program: false,
            rom: flash,
            typing: VecDeque::new(),
            pasting: VecDeque::new(),
            gamepads: [Gamepad::default(); 2],
            mouse: Mouse::default(),
            reset_held: false,
            nvram_file: None,
            name: String::new(),
            rom_crc: crc32(rom),
            samples: Vec::new(),
            sampler: None,
            sounding: ((0, 0), (0, 0)),
            sounded: 0,
            limiter: 1.0,
        };
        x16.i2c.rtc.set(clock::now());
        x16.port_a_changed();
        Ok(x16)
    }

    /// What's on RESET: the bank registers, the VIAs, VERA, I2C's lines.
    fn reset_devices(&mut self) {
        self.catch_up();
        (self.ram[0], self.ram[1], self.rom_bank) = (0, 0, 0);
        for via in &mut self.vias {
            via.reset();
        }
        self.vera.reset();
        self.ym = Ym2151::new();
        self.network.reset();
        if let Some(fs) = &mut self.host_fs {
            fs.reset();
        }
        self.starting = self.has_program;
        self.port_a_changed();
        self.port_b_changed();
        self.count();
    }

    /// Device 8 the folder `root`, as x16emu's HostFS has it, starting in
    /// `start_in`; `program`, if there's one, loaded and run at BASIC's
    /// first prompt, as x16emu's -prg and -run have it, `LOAD":*",8,1`.
    pub fn share_folder(&mut self, root: &Path, start_in: &Path, program: Option<PathBuf>) {
        self.has_program = program.is_some();
        self.starting = self.has_program;
        self.host_fs = Some(HostFs::new(root, start_in, program));
        // As x16emu finds them: STATUS from READST's LDA, ORA and STA of
        // it; CMDR-DOS's flags from ACPTR's first instruction, a BIT.
        let rom = |addr: u16| self.rom[addr as usize - 0xC000];
        let word = |addr: u16| u16::from_le_bytes([rom(addr), rom(addr + 1)]);
        let readst = word(0xFFB8);
        self.kernal_status = (rom(0xFFB7) == 0x4C && (0xC000..0xFFF0).contains(&readst))
            .then(|| {
                let at = [readst + 1, readst + 4, readst + 7].map(word);
                let ops = [rom(readst), rom(readst + 3), rom(readst + 6)];
                (ops == [0xAD, 0x0D, 0x8D] && at[0] == at[1] && at[0] == at[2]).then_some(at[0])
            })
            .flatten();
        let acptr = word(0xFFA6);
        self.dos_flags = (rom(0xFFA5) == 0x4C && (0xC000..0xFFF0).contains(&acptr))
            .then(|| (rom(acptr) == 0x2C).then(|| word(acptr + 1)))
            .flatten()
            .filter(|flags| (0x0200..0x0400).contains(flags));
    }

    /// What's at `addr` of the ROM bank in, or the cartridge's, as it's
    /// read without its being a read.
    fn peek_rom(&self, addr: u16) -> u8 {
        match (self.rom_bank as usize, &self.cartridge) {
            (bank, _) if bank < ROM_BANKS => self.rom[bank * ROM_BANK + (addr as usize - 0xC000)],
            (bank, Some(cartridge)) => cartridge.read(bank as u8, addr),
            _ => 0,
        }
    }

    /// Whether the ROM bank in is the KERNAL's, as x16emu tells it: "MIST"
    /// at `$FFF6`, or at `$C008`.
    fn is_kernal(&self) -> bool {
        let says = |at: u16| (0..4).map(|i| self.peek_rom(at + i)).eq(*b"MIST");
        says(0xFFF6) || says(0xC008)
    }

    /// The KERNAL's call at `registers.pc` done by device 8's folder, if it's
    /// one of those x16emu does (its IEEE calls), and the folder's: the
    /// registers as it leaves them, STATUS as it says, CMDR-DOS's flags
    /// its; whether it was. BASIC's first prompt, its program's typed.
    fn host_call(&mut self, registers: &mut Registers) -> bool {
        if registers.pc == 0xFFCF {
            if std::mem::take(&mut self.starting) {
                self.type_text("LOAD\":*\",8,1\nRUN\n");
            }
            return false;
        }
        if !self.is_kernal() {
            return false;
        }
        let Some(mut fs) = self.host_fs.take() else {
            return false;
        };
        let mut after = *registers;
        let at = u16::from_le_bytes([registers.x, registers.y]);
        let (a, carry) = (registers.a, registers.carry);
        let counted = |done: Done, count: u16, after: &mut Registers| {
            if done != Done::Unsupported {
                [after.x, after.y] = count.to_le_bytes();
                after.carry = false;
            }
            done
        };
        let done = match registers.pc {
            0xFF44 => {
                let (done, count) = fs.macptr(self, at, a, carry);
                counted(done, count, &mut after)
            }
            0xFEB1 => {
                let (done, count) = fs.mciout(self, at, a, carry);
                counted(done, count, &mut after)
            }
            0xFF93 => fs.second(a),
            0xFF96 => fs.tksa(a),
            0xFFA5 => {
                let (done, byte) = fs.acptr();
                (after.a, after.carry, after.zero) = (byte, false, byte == 0);
                done
            }
            0xFFA8 => {
                after.carry = false;
                fs.ciout(a)
            }
            0xFFAB => fs.untalk(),
            0xFFAE => fs.unlisten(),
            0xFFB1 => {
                after.carry = false;
                fs.listen(a)
            }
            0xFFB4 => {
                after.carry = false;
                fs.talk(a)
            }
            _ => Done::NotOurs,
        };
        let flags = (fs.active, fs.error_flag);
        self.host_fs = Some(fs);
        match done {
            Done::NotOurs => return false,
            Done::Unsupported => after.carry = true,
            Done::Status(status) => {
                if let (Some(status), Some(at)) = (status, self.kernal_status) {
                    self.ram[at as usize] = status;
                }
            }
        }
        if let Some(at) = self.dos_flags {
            let (active, error) = flags;
            let kept = self.ram[at as usize] & !0x30;
            self.ram[at as usize] = kept | (active as u8) << 4 | (error as u8) << 5;
        }
        *registers = after;
        true
    }

    /// VIA 1's port A as it's set: I2C's lines as the CPU has them, and
    /// SDA as a device does; the SNES controllers latched or clocked, and
    /// their data.
    fn port_a_changed(&mut self) {
        self.catch_up();
        let via = &self.vias[0];
        // A pin's high unless it's an output set low: pulled up, let go.
        let high = |pin: u8| via.ddra & pin == 0 || via.ora & pin != 0;
        let (scl, sda, latch, clock) = (high(SCL), high(SDA), high(LATCH), high(CLOCK));
        self.i2c.lines(scl, sda);
        self.count();
        if latch {
            for (pad, gamepad) in self.pads.iter_mut().zip(self.gamepads) {
                pad.shifting = Snes::buttons(gamepad);
                pad.shift();
            }
        } else if clock && !self.clock {
            for pad in &mut self.pads {
                pad.shift();
            }
        }
        (self.latch, self.clock) = (latch, clock);
        // Controllers 3 and 4 aren't there: their data's pulled up.
        let data = (self.pads[0].data as u8) << 7 | (self.pads[1].data as u8) << 6 | 0x30;
        let lines = self.i2c.sda() as u8 | (scl as u8) << 1 | (latch as u8) << 2;
        self.vias[0].pa_in = lines | (clock as u8) << 3 | data;
    }

    /// VIA 1's port B as it's set: the IEC bus's CLK and DATA low as it
    /// pulls them, nothing else on it.
    fn port_b_changed(&mut self) {
        let via = &self.vias[0];
        let pulling = |pin: u8| via.ddrb & pin != 0 && via.orb & pin != 0;
        let mut pins = 0xFF;
        if pulling(CLK_OUT) {
            pins &= !CLK_IN;
        }
        if pulling(DATA_OUT) {
            pins &= !DATA_IN;
        }
        self.vias[0].pb_in = pins;
    }

    /// An access at 2 MHz: its cycles more.
    fn slow(&mut self) {
        for _ in 0..SLOW {
            self.cycle();
        }
        self.stolen += SLOW;
    }

    /// A cycle of all that's clocked with the CPU: the VIAs', whose
    /// timers are read as they count; the rest's, as they're due.
    fn cycle(&mut self) {
        for via in &mut self.vias {
            via.tick();
        }
        self.nmi = self.nmi.saturating_sub(1);
        self.gone += 1;
        if self.gone >= self.until {
            self.catch_up();
        }
    }

    /// VERA, the YM2151 and the sound brought up to date, run the
    /// cycles gone by: no more than until the first's due, as they're
    /// counted down to it, so as it is each cycle at a time. And those
    /// until the next is due counted. To be done as any's reached, before
    /// it's read or written; and the count made again after (`count`).
    fn catch_up(&mut self) {
        let gone = std::mem::take(&mut self.gone);
        if gone > 0 {
            if self.sampler.is_some() {
                // The sound as it was, but for the last cycle.
                self.sounded += gone - 1;
            }
            self.vera.run(gone);
            self.network.run(gone);
            let ym_clock = self.ym_clock as u64 + gone as u64 * YM_CLOCK_HZ as u64;
            self.ym_clock = (ym_clock % CLOCK_HZ as u64) as u32;
            let ym_ticks = (ym_clock / CLOCK_HZ as u64) as u32;
            if ym_ticks > 0 {
                self.ym.run(ym_ticks);
            }
            if self.sampler.is_some() {
                let sounding = (self.vera.sound(), self.ym.output());
                if sounding != self.sounding {
                    self.sample();
                    self.sounding = sounding;
                }
                self.sounded += 1;
            }
        }
        self.count();
    }

    /// The cycles until VERA, the YM2151 or the network card is next due,
    /// counted.
    fn count(&mut self) {
        // The YM2151's ticks to its next, as the CPU's cycles.
        let ym_due = (self.ym.due() as u64 * CLOCK_HZ as u64 - self.ym_clock as u64)
            .div_ceil(YM_CLOCK_HZ as u64);
        self.until = self
            .vera
            .due()
            .min(self.network.due())
            .min(ym_due.min(u32::MAX as u64) as u32);
    }

    /// The sound as it's sounded since it last changed, sampled.
    fn sample(&mut self) {
        let Some(sampler) = &mut self.sampler else {
            return;
        };
        // As x16emu mixes them: VERA's twice, the YM's once, of 16 bits.
        let (vera, ym) = self.sounding;
        let level = |vera: i32, ym: i16| (vera * 2 + ym as i32) as f32 / 32768.0;
        let levels = [level(vera.0, ym.0), level(vera.1, ym.1)];
        let (limiter, samples) = (&mut self.limiter, &mut self.samples);
        sampler.hold(levels, std::mem::take(&mut self.sounded), |sample| {
            // x16emu's limiter: the gain cut to fit at once, then up by a
            // 65,536th of full a sample.
            let peak = sample[0].abs().max(sample[1].abs());
            if peak > 1.0 {
                *limiter = limiter.min(1.0 / peak);
            }
            let gain = *limiter * VOLUME;
            samples.extend(sample.map(|level| level * gain));
            *limiter = (*limiter + 1.0 / 65536.0).min(1.0);
        });
    }

    /// Its clock's RAM kept in the file at `path`: read from it, if it's
    /// there, else from where it was kept `before`; and saved to `path` as
    /// it's written.
    pub fn keep_nvram(&mut self, path: &Path, before: &Path) {
        if let Ok(saved) = files::read(path).or_else(|_| files::read(before)) {
            let ram = &mut self.i2c.rtc.ram;
            let len = saved.len().min(ram.len());
            ram[..len].copy_from_slice(&saved[..len]);
        }
        self.nvram_file = Some(path.to_path_buf());
    }

    /// Its banked RAM, `kb` of it, in 8K banks, as x16emu's -ram has it: a
    /// multiple of 8, to 2M; the banks past it nothing, as with 512K.
    pub fn set_ram_kb(&mut self, kb: u32) -> Result<(), String> {
        if kb == 0 || !kb.is_multiple_of(8) || kb > RAM_KB_MOST {
            return Err(format!("{kb}K of RAM: it's to be a multiple of 8, to 2048"));
        }
        self.banked = vec![0; kb as usize * 1024];
        Ok(())
    }

    /// How many 8K banks of RAM it has.
    fn ram_banks(&self) -> usize {
        self.banked.len() / BANK
    }

    /// `cartridge` put in its slot, as it's off: its NVRAM, if it has any,
    /// read from the file at `path`, if it's there, and kept there as it's
    /// written.
    pub fn insert(&mut self, mut cartridge: Cartridge, path: Option<&Path>) {
        if let Some(path) = path.filter(|_| cartridge.has_nvram()) {
            if let Ok(saved) = files::read(path) {
                cartridge.restore_nvram(&saved);
            }
            self.cartridge_file = Some(path.to_path_buf());
        }
        self.cartridge = Some(cartridge);
    }

    /// The keys typed moved on to the SMC, as it has room.
    fn type_on(&mut self) {
        while let Some(&code) = self.typing.front() {
            if !self.i2c.smc.key(code) {
                break;
            }
            self.typing.pop_front();
        }
    }

    /// The pointer's moves since the last frame, and its buttons, sent as
    /// the mouse's packets, as many as the SMC has room for; what isn't
    /// sent is sent with the next.
    fn move_mouse(&mut self, pointer: Pointer) {
        let buttons = pointer.buttons[0] as u8 | (pointer.buttons[1] as u8) << 1;
        let (Some(from), Some(to)) = (self.mouse.at, pointer.at) else {
            // Onto the picture, or off it: from there on.
            self.mouse.at = pointer.at;
            if buttons != self.mouse.buttons && self.i2c.smc.mouse(buttons, 0, 0) {
                self.mouse.buttons = buttons;
            }
            return;
        };
        // Up, for the mouse.
        let (mut x, mut y) = (
            (to.0 - from.0).round() as i32,
            (from.1 - to.1).round() as i32,
        );
        let mut sent = (0, 0);
        while x != 0 || y != 0 || buttons != self.mouse.buttons {
            let (dx, dy) = (x.clamp(-256, 255), y.clamp(-256, 255));
            if !self.i2c.smc.mouse(buttons, dx as i16, dy as i16) {
                break;
            }
            self.mouse.buttons = buttons;
            (x, y, sent) = (x - dx, y - dy, (sent.0 + dx, sent.1 + dy));
        }
        self.mouse.at = Some((from.0 + sent.0 as f32, from.1 - sent.1 as f32));
    }

    /// Whether the text map at `base` has ISO-8859's codes, not PETSCII's
    /// screen codes: as the KERNAL's in ISO mode, or with letters where
    /// ISO's are, far more than where PETSCII's are.
    fn iso_text(&self, base: usize, width: usize, across: usize, down: usize) -> bool {
        if self.ram[MODE] & ISO != 0 {
            return true;
        }
        let (mut iso, mut petscii) = (0, 0);
        for row in 0..down {
            for column in 0..across {
                match self.vera.peek(base + (row * width + column) * 2) {
                    0x41..=0x5A | 0x61..=0x7A => iso += 1,
                    code if (1..=26).contains(&(code & 0x7F)) => petscii += 1,
                    _ => {}
                }
            }
        }
        iso > petscii * 4
    }

    /// Row `row` of a text map at `base`, `width` cells to a row, its first
    /// `across` as text: their screen codes as upper case and graphics have
    /// them, the graphics as spaces; or, `iso`, as ISO-8859 has them, what
    /// isn't printable as spaces.
    fn row_text(&self, base: usize, width: usize, row: usize, across: usize, iso: bool) -> String {
        (0..across)
            .map(|column| {
                let code = self.vera.peek(base + (row * width + column) * 2);
                if iso {
                    return match code {
                        0x20..=0x7E | 0xA0..=0xFF => code as char,
                        _ => ' ',
                    };
                }
                let code = code & 0x7F;
                match code {
                    0x00 => '@',
                    0x01..=0x1A => (b'A' + code - 1) as char,
                    0x1B => '[',
                    0x1D => ']',
                    0x20..=0x3F => code as char,
                    _ => ' ',
                }
            })
            .collect::<String>()
            .trim_end()
            .to_string()
    }
}

impl Bus for X16 {
    fn read(&mut self, addr: u16) -> u8 {
        let open = (addr >> 8) as u8;
        match addr {
            0x0000..=0x9EFF => self.ram[addr as usize],
            0x9F00..=0x9F0F => self.vias[0].read(addr as u8),
            0x9F10..=0x9F1F => self.vias[1].read(addr as u8),
            0x9F20..=0x9F3F => {
                self.catch_up();
                let value = self.vera.read(addr as u8);
                self.count();
                value
            }
            0x9F40..=0x9F5F => {
                self.slow();
                self.catch_up();
                // The YM2151's status; its other address, nothing.
                if addr & 1 != 0 {
                    self.ym.status()
                } else {
                    open
                }
            }
            0x9F60..=0x9F9F => open,
            network_card::BASE..=network_card::END => {
                self.slow();
                self.catch_up();
                let value = self.network.read(addr);
                self.count();
                value
            }
            0x9FA0..=0x9FFF => {
                self.slow();
                open
            }
            0xA000..=0xBFFF => match self.ram[0] as usize {
                bank if bank < self.ram_banks() => {
                    self.banked[bank * BANK + (addr as usize - 0xA000)]
                }
                _ => open,
            },
            0xC000..=0xFFFF => match (self.rom_bank, &self.cartridge) {
                (bank, _) if (bank as usize) < ROM_BANKS => {
                    self.rom[bank as usize * ROM_BANK + (addr as usize - 0xC000)]
                }
                (bank, Some(cartridge)) => cartridge.read(bank, addr),
                _ => open,
            },
        }
    }

    fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0x0001 => (self.ram[1], self.rom_bank) = (value, value),
            0x0000..=0x9EFF => self.ram[addr as usize] = value,
            0x9F00..=0x9F0F => {
                self.vias[0].write(addr as u8, value);
                match addr & 0x0F {
                    0x1 | 0x3 | 0xF => self.port_a_changed(),
                    0x0 | 0x2 => self.port_b_changed(),
                    _ => {}
                }
            }
            0x9F10..=0x9F1F => self.vias[1].write(addr as u8, value),
            0x9F20..=0x9F3F => {
                self.catch_up();
                self.vera.write(addr as u8, value);
                self.count();
            }
            0x9F40..=0x9F5F => {
                self.slow();
                self.catch_up();
                if addr & 1 == 0 {
                    self.ym.write_address(value);
                } else {
                    self.ym.write_data(value);
                }
                self.count();
            }
            0x9F60..=0x9F9F => {}
            network_card::BASE..=network_card::END => {
                self.slow();
                self.catch_up();
                self.network.write(addr, value);
                self.count();
            }
            0x9FA0..=0x9FFF => self.slow(),
            0xA000..=0xBFFF => {
                let bank = self.ram[0] as usize;
                if bank < self.ram_banks() {
                    self.banked[bank * BANK + (addr as usize - 0xA000)] = value;
                }
            }
            // ROM, not written; a cartridge's, as it has it.
            0xC000..=0xFFFF => {
                if let (bank @ 32.., Some(cartridge)) = (self.rom_bank, &mut self.cartridge) {
                    cartridge.write(bank, addr, value);
                }
            }
        }
    }

    /// A cycle: the chips'; and what the SMC's been asked, done.
    fn tick(&mut self) {
        self.cycle();
        if self.resetting {
            self.resetting = false;
            self.reset_devices();
        }
        match self.i2c.smc.asked.take() {
            Some(Asked::Reset) => self.resetting = true,
            Some(Asked::PowerOff) => {
                self.powered_off = true;
                self.vera.picture.fill(0);
            }
            Some(Asked::Nmi) => self.nmi = NMI_CYCLES,
            None => {}
        }
    }

    fn reset_held(&self) -> bool {
        self.reset_held || self.resetting || self.powered_off
    }

    fn vector_pull(&mut self, pulling: bool) {
        if pulling {
            self.rom_bank = 0;
        }
    }

    /// What's pasted, into the KERNAL's keyboard buffer as it has room,
    /// as x16emu does: only with interrupts let in, the KERNAL taking from
    /// it with them masked.
    fn between_instructions(&mut self, masked: bool) {
        if masked || self.pasting.is_empty() {
            return;
        }
        let iso = self.ram[MODE] & ISO != 0;
        let mut held = self.banked[NDX] as usize;
        while held < KEYD_SIZE {
            let Some((petscii, in_iso)) = self.pasting.pop_front() else {
                break;
            };
            if let Some(c) = if iso { in_iso } else { petscii } {
                self.banked[KEYD + held] = c;
                held += 1;
            }
        }
        self.banked[NDX] = held as u8;
    }

    /// The KERNAL's calls x16emu's HostFS has, from `$FEA8` up, with device
    /// 8 a folder.
    fn traps(&self, pc: u16) -> bool {
        pc >= 0xFEA8 && self.host_fs.is_some()
    }

    fn trap(&mut self, registers: &mut Registers) -> bool {
        self.host_call(registers)
    }

    fn irq(&self) -> bool {
        self.vera.irq()
            || self.vias[0].irq()
            || self.vias[1].irq()
            || self.ym.irq()
            || self.network.irq()
    }

    fn nmi(&self) -> bool {
        self.nmi > 0
    }

    fn stolen(&mut self) -> u32 {
        std::mem::take(&mut self.stolen)
    }

    /// At a frame's end: its sound sampled as far as it's sounded; VERA's
    /// clocks up to date, as they're kept in a saved state.
    fn hand_back(&mut self) -> bool {
        let ended = self.vera.frame_ended();
        if ended {
            self.catch_up();
            self.sample();
        }
        ended
    }
}

impl Machine for X16 {
    fn picture(&mut self) -> Picture<'_> {
        Picture {
            pixels: &self.vera.picture,
            width: WIDTH,
            height: HEIGHT,
        }
    }

    fn title(&self) -> String {
        format!("Commander X16   {}", self.name)
            .trim_end()
            .to_string()
    }

    /// Its sound sampled from now: the cycles before, run, not counted.
    fn sound_on(&mut self) {
        self.catch_up();
        self.sampler = Some(Sampler::new(CLOCK_HZ));
    }

    fn sound(&mut self) -> &mut Vec<f32> {
        &mut self.samples
    }

    fn debug(&self) -> Vec<String> {
        vec![
            format!(
                "X16 RAM BANK {:02X} ROM BANK {:02X} ($01 {:02X})",
                self.ram[0], self.rom_bank, self.ram[1]
            ),
            format!(
                "KEYS {} TYPING {} PASTING {}",
                self.i2c.smc.keys.len(),
                self.typing.len(),
                self.pasting.len()
            ),
        ]
    }

    fn key(&mut self, key: Key) {
        self.typing.extend(keyboard::codes(key));
        self.type_on();
    }

    fn keyboard(&self) -> bool {
        true
    }

    /// Text pasted, into the KERNAL's keyboard buffer, as fast as it's
    /// taken, as x16emu pastes: in PETSCII, its letters as they're
    /// written; but with none in lower case, all of them unshifted, as
    /// letters, not the graphics they'd be shifted in the X16's first
    /// character set, upper case and graphics. Or, if the KERNAL's in ISO
    /// mode as it's put in, in ISO-8859-15, as it's written.
    fn type_text(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n");
        let fold = !text.bytes().any(|c| c.is_ascii_lowercase());
        self.pasting.extend(text.chars().map(|c| {
            let petscii = keyboard::petscii(if fold { c.to_ascii_lowercase() } else { c });
            (petscii, keyboard::iso(c))
        }));
    }

    fn screen_text(&self) -> Option<String> {
        let (base, width, across, down) = self.vera.text_map(1)?;
        let iso = self.iso_text(base, width, across, down);
        let rows: Vec<String> = (0..down)
            .map(|row| self.row_text(base, width, row, across, iso))
            .collect();
        let first = rows.iter().position(|row| !row.is_empty())?;
        let last = rows.iter().rposition(|row| !row.is_empty())?;
        Some(rows[first..=last].join("\n"))
    }

    /// The controllers, the keys and the mouse; the network card's frame,
    /// its modem's I/O.
    fn input(&mut self, input: Input) {
        self.gamepads = [input.gamepads[0], input.gamepads[1]];
        self.type_on();
        self.move_mouse(input.pointer);
        self.catch_up();
        self.network.frame();
        self.count();
    }

    fn light(&mut self) -> bool {
        let card = std::mem::take(&mut self.vera.sd_card().used);
        let folder = self
            .host_fs
            .as_mut()
            .is_some_and(|fs| std::mem::take(&mut fs.used));
        self.i2c.smc.activity_light || card || folder
    }

    /// A mouse while a program has it on: as the KERNAL's asked the SMC
    /// for its packets.
    fn has_mouse(&self) -> bool {
        self.i2c.smc.mouse_on()
    }

    fn raw_keys(&self) -> bool {
        true
    }

    fn controls_system(&self) -> Option<System> {
        Some(System::X16)
    }

    /// The key in its place pressed or let go, after what's typed already.
    fn key_change(&mut self, key: Scancode, down: bool) {
        if let Some(code) = keyboard::change(key, down) {
            self.typing.push_back(code);
            self.type_on();
        }
    }

    /// Its clock's RAM, and its cartridge's NVRAM, saved as they're
    /// written.
    fn keep_saved(&mut self, closing: bool) {
        if let (true, Some(fs)) = (closing, &mut self.host_fs) {
            fs.flush();
        }
        if let (Some(path), Some(cartridge)) = (&self.cartridge_file, &mut self.cartridge)
            && std::mem::take(&mut cartridge.nvram_written)
        {
            files::save_later(path, cartridge.nvram());
        }
        let Some(path) = &self.nvram_file else { return };
        if std::mem::take(&mut self.i2c.rtc.ram_written) {
            files::save_later(path, self.i2c.rtc.ram.clone());
        }
    }

    fn leave_out_picture(&mut self, leave_out: bool) -> bool {
        self.vera.leave_out = leave_out;
        leave_out
    }

    /// Its Reset button, held; let go, it's reset, and on if it was off.
    fn reset_button(&mut self, held: bool) {
        if self.reset_held && !held {
            self.powered_off = false;
            self.reset_devices();
        }
        self.reset_held = held;
    }

    fn identity(&self) -> String {
        let cartridge = self.cartridge.as_ref().map_or(String::new(), |cartridge| {
            format!(", cartridge {:08X}", cartridge.crc)
        });
        // Its RAM, if it's not as it's sold, 512K.
        let ram = match self.ram_banks() {
            RAM_BANKS => String::new(),
            banks => format!(", {}K RAM", banks * 8),
        };
        // Its states' second form, the ROM bank in kept apart from $01: one
        // of the first not loaded as one of these.
        format!("Commander X16 2, ROM {:08X}{ram}{cartridge}", self.rom_crc)
    }

    fn keep(&mut self, running: &mut X16) {
        use std::mem::take;
        self.rom = take(&mut running.rom);
        if let (Some(cartridge), Some(running)) = (&mut self.cartridge, &mut running.cartridge) {
            cartridge.keep(running);
        }
        self.cartridge_file = take(&mut running.cartridge_file);
        self.host_fs = running.host_fs.take();
        (self.kernal_status, self.dos_flags) = (running.kernal_status, running.dos_flags);
        (self.starting, self.has_program) = (running.starting, running.has_program);
        self.network = take(&mut running.network);
        self.vera.sd_card().image = running.vera.sd_card().image.take();
        self.typing = take(&mut running.typing);
        self.pasting = take(&mut running.pasting);
        self.gamepads = running.gamepads;
        self.mouse = running.mouse;
        self.nvram_file = take(&mut running.nvram_file);
        self.vera.picture = take(&mut running.vera.picture);
        self.name = take(&mut running.name);
        self.rom_crc = running.rom_crc;
        self.samples = take(&mut running.samples);
        self.sampler = running.sampler.take();
        (self.sounding, self.sounded) = (running.sounding, running.sounded);
        self.limiter = running.limiter;
    }
}

/// Its ROM's file, as it's looked for in ROM_FOLDER: rom.bin there, or the
/// last of its folders' by name that has one.
pub fn rom_file() -> Option<PathBuf> {
    let folder = Path::new(ROM_FOLDER);
    let rom = folder.join("rom.bin");
    if rom.exists() {
        return Some(rom);
    }
    let mut releases: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path().join("rom.bin")))
        .filter(|rom| rom.exists())
        .collect();
    releases.sort();
    releases.pop()
}

/// The files of the game at `path`, for its card: a zip's, a folder's
/// (and its folders'), or a program's alone.
pub fn game_files(path: &Path) -> Result<Vec<card::CardFile>, String> {
    let shown = path.display();
    if files::is_folder(path) {
        let mut found = Vec::new();
        let mut folders = vec![(path.to_path_buf(), String::new())];
        while let Some((folder, prefix)) = folders.pop() {
            for entry in files::list(&folder).map_err(|e| format!("{shown}: {e}"))? {
                let name = entry
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned());
                let Some(name) = name else { continue };
                let inside = format!("{prefix}{name}");
                if files::is_folder(&entry) {
                    folders.push((entry, format!("{inside}/")));
                } else {
                    found.push((
                        inside,
                        files::read(&entry).map_err(|e| format!("{shown}: {e}"))?,
                    ));
                }
            }
        }
        return Ok(found);
    }
    let bytes = files::read(path).map_err(|e| format!("{shown}: {e}"))?;
    if bytes.starts_with(b"PK\x03\x04") {
        return crate::host::zip::all_files(&bytes).map_err(|e| format!("{shown}: {e}"));
    }
    let name = path
        .file_name()
        .map_or(String::new(), |name| name.to_string_lossy().into_owned());
    Ok(vec![(name, bytes)])
}

/// Other machines' files, by their endings: a folder holding any isn't a
/// game's.
const OTHERS: [&str; 13] = [
    "nes", "fds", "a26", "a78", "zip", "dsk", "do", "po", "nib", "woz", "hdv", "2mg", "crt",
];
/// The most a game's folder holds, all of it going on its card.
const GAME_FOLDER_MOST: u64 = 64 << 20;

/// The game at `path`: a program's (a .PRG) its folder, if that's all a
/// game's; else, and a zip's or a folder's, itself.
pub fn game_of(path: &Path) -> PathBuf {
    let program = !files::is_folder(path)
        && path
            .extension()
            .is_some_and(|ending| ending.eq_ignore_ascii_case("prg"));
    match path.parent().filter(|_| program) {
        Some(folder) if is_game_folder(folder) => folder.to_path_buf(),
        _ => path.to_path_buf(),
    }
}

/// Whether `folder`'s all a game's: nothing of another machine's in it or
/// its folders, and 64M at most, as a folder of a program and its data is;
/// not a folder of others' games a program's found among.
fn is_game_folder(folder: &Path) -> bool {
    let (mut size, mut folders) = (0, vec![folder.to_path_buf()]);
    while let Some(at) = folders.pop() {
        let Ok(entries) = files::list(&at) else {
            return false;
        };
        for entry in entries {
            if files::is_folder(&entry) {
                folders.push(entry);
                continue;
            }
            let ending = entry
                .extension()
                .map(|end| end.to_string_lossy().to_lowercase());
            size += files::size(&entry).unwrap_or(0);
            if ending.is_some_and(|end| OTHERS.contains(&end.as_str())) || size > GAME_FOLDER_MOST {
                return false;
            }
        }
    }
    true
}

/// Whether the file at `path` is a cartridge's, as x16emu's -cart has them:
/// a .crt.
pub fn is_cartridge(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ending| ending.eq_ignore_ascii_case("crt"))
}

/// The cartridge in the file at `path`: a .crt, or an image of its banks
/// from 32.
pub fn cartridge(path: &Path) -> Result<Cartridge, String> {
    let shown = path.display();
    let bytes = files::read(path).map_err(|e| format!("{shown}: {e}"))?;
    Cartridge::from_file(&bytes, is_cartridge(path)).map_err(|e| format!("{shown}: {e}"))
}

/// What's known of the X16 game at `path`, its file's `bytes` (a zip; or a
/// program, of its folder's game, or alone; or a cartridge), as `cpu_emu
/// facts` says it: its CRC, and as its board, its program, or that it's a
/// cartridge and its ROM's size; or why it's not a game.
pub fn facts_of(path: &Path, bytes: &[u8]) -> String {
    let crc = crate::host::zip::crc32(bytes);
    if is_cartridge(path) {
        let (board, problem) = match Cartridge::from_crt(bytes) {
            Ok(cartridge) => (
                format!(" CARTRIDGE {}K", cartridge.rom_size() / 1024),
                String::new(),
            ),
            Err(problem) => (" CARTRIDGE".to_string(), problem),
        };
        return format!(
            "{crc:08X}\tCOMMANDER X16{board}\t0\t0\t{problem}\t{}",
            path.display()
        );
    }
    let game = game_of(path);
    let name = game
        .file_stem()
        .map_or(String::new(), |name| name.to_string_lossy().into_owned());
    let files = if game != path {
        game_files(&game)
    } else if bytes.starts_with(b"PK\x03\x04") {
        crate::host::zip::all_files(bytes)
    } else {
        let file = path
            .file_name()
            .map_or(String::new(), |name| name.to_string_lossy().into_owned());
        Ok(vec![(file, bytes.to_vec())])
    };
    let game = files.and_then(|files| card::game(&name, files));
    let (program, problem) = match game {
        Ok(game) => (format!(" {}", game.program), String::new()),
        Err(problem) => (String::new(), problem.replace(['\t', '\n'], " ")),
    };
    format!(
        "{crc:08X}\tCOMMANDER X16{program}\t0\t0\t{problem}\t{}",
        path.display()
    )
}

/// Whether the zip `bytes` is an X16 game's: a program in it, as BASIC
/// loads one.
pub fn is_game_zip(bytes: &[u8]) -> bool {
    let names = crate::host::zip::names(bytes).unwrap_or_default();
    let maybe = |name: &String| {
        let name = name.rsplit('/').next().unwrap_or(name);
        !name.is_empty()
            && name
                .rsplit_once('.')
                .is_none_or(|(_, end)| end.eq_ignore_ascii_case("prg"))
    };
    names.iter().any(maybe)
        && crate::host::zip::all_files(bytes).is_ok_and(|files| {
            files
                .iter()
                .any(|(path, bytes)| card::is_program(path, bytes))
        })
}

/// The name of the game at `path`, as it's shown: its zip's, its folder's,
/// its program's.
pub fn game_name(path: &Path) -> String {
    game_of(path)
        .file_stem()
        .map_or(String::new(), |name| name.to_string_lossy().into_owned())
}

/// The card at `card` made for the game at `game`, as Open Bus played an
/// X16 game from a card of its own before its folder was device 8: for the
/// tests of what's on one moved into its game's folder (`game::move_card`).
#[cfg(test)]
pub fn make_card(game: &Path, card: &Path) -> Result<(), String> {
    let game = &game_of(game);
    let name = game
        .file_stem()
        .map_or(String::new(), |name| name.to_string_lossy().into_owned());
    let made = game_files(game).and_then(|files| card::game(&name, files));
    let shown = card.display();
    let mut files = match made {
        Ok(made) => made.files,
        // The game gone, or broken: its card, as it is, if there's one.
        Err(_) if files::exists(card) => return Ok(()),
        Err(e) => return Err(e),
    };
    let fingerprint = card::fingerprint(&files);
    if files::exists(card) {
        // Who made it, as its first megabyte, its MBR and boot sector, say.
        let head = files::read_at(card, 0, card::HEAD).map_err(|e| format!("{shown}: {e}"))?;
        let made = card::made(&head);
        if matches!(made, card::Made::Game(was) if was == fingerprint) || made == card::Made::Other
        {
            return Ok(());
        }
        let mut image = files::read(card).map_err(|e| format!("{shown}: {e}"))?;
        let kept = match card::files_of(&image) {
            Ok(kept) => {
                // A card from before fingerprints: made again only if
                // its game's programs have changed, so a file it came
                // with and has saved over (its high scores, say) stays.
                let same = |(path, bytes): &card::CardFile| {
                    kept.iter()
                        .any(|(on, was)| on.eq_ignore_ascii_case(path) && was == bytes)
                };
                let programs = files
                    .iter()
                    .filter(|(path, bytes)| card::is_program(path, bytes));
                if made == card::Made::Before && programs.clone().all(same) {
                    card::stamp(&mut image, fingerprint);
                    return files::save(card, &image).map_err(|e| format!("{shown}: {e}"));
                }
                kept
            }
            // Not to be read: kept as it is, rather than lose what's
            // saved on it.
            Err(e) => {
                eprintln!("{shown}: {e}; it's kept as it is");
                return Ok(());
            }
        };
        files = card::with_kept(files, kept);
    }
    let mut image = card::card(&files, clock::now())?;
    card::stamp(&mut image, fingerprint);
    files::save(card, &image).map_err(|e| format!("{shown}: {e}"))
}

/// A card at `card`, blank, as a new one's formatted, if there isn't one
/// there yet.
pub fn blank_card(card: &Path) -> Result<(), String> {
    if files::exists(card) {
        return Ok(());
    }
    let image = card::card(&[], clock::now())?;
    files::save(card, &image).map_err(|e| format!("{}: {e}", card.display()))
}

/// The X16 with the ROM at `rom`, turned on, its SD card the image at
/// `sd_card`, if there's one; in its slot `cartridge`, if there's one, its
/// NVRAM kept in the file it's given. Its CPU still to be fitted (`fitted`).
pub fn board(
    rom: &str,
    sd_card: Option<&str>,
    cartridge: Option<(Cartridge, Option<&Path>)>,
) -> Result<X16, String> {
    let path = Path::new(rom);
    let bytes = files::read(path).map_err(|e| format!("{rom}: {e}"))?;
    let mut x16 = X16::new(&bytes).map_err(|e| format!("{rom}: {e}"))?;
    if let Some(image) = sd_card {
        x16.vera.sd_card().image = Some(sd_card::Image::open(Path::new(image))?);
    }
    if let Some((cartridge, nvram)) = cartridge {
        x16.insert(cartridge, nvram);
    }
    x16.name = path
        .parent()
        .and_then(Path::file_name)
        .map_or(String::new(), |name| name.to_string_lossy().into_owned());
    Ok(x16)
}

/// `x16` with a CPU in its socket, `variant` of its kind, reset: the WDC
/// 65C02 it's sold with, or a WDC 65C816, which the board takes in its
/// place, as x16emu's -c816 has it. The board doesn't latch the 816's bank
/// byte, so its 16M is the 65C02's 64K over and over; VPB, as it pulls a
/// vector, has ROM bank 0, as for the 65C02.
pub fn fitted<C: Cpu<Bus = X16>>(x16: X16, variant: C::Variant) -> C {
    let mut cpu = C::with_bus(x16, variant, CLOCK_HZ);
    cpu.reset();
    cpu
}

/// The X16 as `board` has it, with the WDC 65C02 it's sold with.
pub fn build(
    rom: &str,
    sd_card: Option<&str>,
    cartridge: Option<(Cartridge, Option<&Path>)>,
) -> Result<Mos6502<X16>, String> {
    Ok(fitted(board(rom, sd_card, cartridge)?, Variant::Wdc65C02))
}

/// The CPUs its socket takes, as `--cpu=` and its settings name them.
pub const CHIPS: [&str; 2] = ["w65c02", "65c816"];

/// How big its picture's shown: half as big again, 960 by 720.
pub fn size() -> (u32, u32) {
    ((WIDTH * 3 / 2) as u32, (HEIGHT * 3 / 2) as u32)
}

/// Device 8: an SD card's image, or a folder of the host's, as it's played
/// from (`game::Played`).
pub enum Drive {
    Card(String),
    Folder(game::Played),
}

/// The X16 as `build` has it, run in a window, `fullscreen` or not, device
/// 8 `drive`, named for its `game`, if it's playing one, or its cartridge;
/// the cartridge at `cartridge_at` in its slot, if there's one, its NVRAM
/// kept as a game's save is, its .srm; its state saved as its cartridge's,
/// or its game's, or its SD card's, or its ROM's, with none. Its banked RAM
/// `ram_kb`; its CPU `chosen`.
#[cfg(not(target_arch = "wasm32"))]
pub fn run(
    rom: &str,
    drive: Drive,
    game: Option<&str>,
    cartridge_at: Option<&str>,
    ram_kb: u32,
    chosen: Chip,
    fullscreen: bool,
) {
    let sd_card = match &drive {
        Drive::Card(card) => Some(card.clone()),
        Drive::Folder(_) => None,
    };
    let sd_card = sd_card.as_deref();
    let nvram = cartridge_at.map(|at| saves::place(&Path::new(at).with_extension("srm")));
    let inserted = cartridge_at.map(|at| {
        let inserted = cartridge(Path::new(at)).unwrap_or_else(|e| panic!("{e}"));
        (inserted, nvram.as_deref())
    });
    let mut x16 = board(rom, sd_card, inserted).unwrap_or_else(|e| panic!("{e}"));
    x16.set_ram_kb(ram_kb).unwrap_or_else(|e| panic!("{e}"));
    if let Drive::Folder(played) = drive {
        x16.share_folder(&played.root, &played.start_in, played.program);
    }
    let before = Path::new(NVRAM_FILE);
    x16.keep_nvram(&saves::machine(NVRAM_SAVE, before), before);
    let phone_book = saves::machine(PHONE_BOOK_SAVE, Path::new(PHONE_BOOK_FILE));
    x16.network.modem.phone_book.keep_in(&phone_book);
    if let Some(game) = game.or(cartridge_at) {
        x16.name = game_name(Path::new(game));
    }
    let first = cartridge_at.or(game).or(sd_card).unwrap_or(rom);
    let state = save_state::path(Path::new(first));
    match chosen {
        Chip::Mos6502(variant) => run_on(fitted::<Mos6502<X16>>(x16, variant), state, fullscreen),
        Chip::W65C816(variant) => run_on(fitted::<W65C816<X16>>(x16, variant), state, fullscreen),
    }
}

/// `cpu`'s X16 run in a window, its state kept at `state`.
#[cfg(not(target_arch = "wasm32"))]
fn run_on<C: Cpu<Bus = X16> + Serialize + serde::de::DeserializeOwned>(
    cpu: C,
    state: PathBuf,
    fullscreen: bool,
) {
    let title = cpu.memory().title();
    let window = Window::new(&title, WIDTH, HEIGHT, size(), fullscreen);
    Host::new(cpu, Box::new(window), state).run();
}

/// The X16's memory as device 8's folder reads and writes it, MACPTR's and
/// MCIOUT's: as the CPU does.
impl host_fs::Memory for X16 {
    fn read(&mut self, addr: u16) -> u8 {
        Bus::read(self, addr)
    }

    fn write(&mut self, addr: u16, value: u8) {
        Bus::write(self, addr, value)
    }
}
