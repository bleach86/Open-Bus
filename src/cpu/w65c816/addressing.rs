//! The 65C816's addressing modes, as WDC's datasheet names them (Table
//! 5-4): where an instruction's operand is, and the cycles finding it
//! takes.

use crate::cpu::bus::{Bus, Signals};
use crate::cpu::w65c816::W65C816;

const VDA: u8 = Signals::VDA;

/// An instruction's addressing mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// i: none, or its registers'.
    Implied,
    /// A.
    Accumulator,
    /// #: in the instruction, 8 bits or 16 as M or X has it.
    Immediate,
    /// r and rl: a branch's offset, 8 bits or 16.
    Relative,
    RelativeLong,
    /// d, d,x, d,y: on the direct page.
    Direct,
    DirectX,
    DirectY,
    /// (d), (d,x), (d),y: at a pointer on the direct page, in the data
    /// bank.
    DirectIndirect,
    DirectIndirectX,
    DirectIndirectY,
    /// [d], [d],y: at a long pointer on the direct page.
    DirectIndirectLong,
    DirectIndirectLongY,
    /// d,s and (d,s),y: on the stack, or at a pointer there.
    StackRelative,
    StackRelativeIndirectY,
    /// a, a,x, a,y: in the data bank.
    Absolute,
    AbsoluteX,
    AbsoluteY,
    /// al, al,x: any of the 16M.
    AbsoluteLong,
    AbsoluteLongX,
    /// (a), (a,x), [a]: a jump's pointer.
    AbsoluteIndirect,
    AbsoluteIndexedIndirect,
    AbsoluteIndirectLong,
    /// s: the stack's, pushed or pulled.
    Stack,
    /// xyc: a block move's two banks.
    BlockMove,
}

/// What's done at the address: an indexed address's extra cycle is taken
/// by a read only if it's needed, by the others always.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
    Modify,
}

/// An operand's address; and whether its next byte is in the same bank,
/// wrapping round in it (the direct page's and the stack's, in bank 0),
/// or the next of all 24 bits (an absolute address's, into the next bank).
#[derive(Clone, Copy)]
pub struct Operand {
    pub addr: u32,
    in_bank: bool,
}

impl Operand {
    fn bank0(addr: u32) -> Self {
        Operand {
            addr: addr & 0xFFFF,
            in_bank: true,
        }
    }

    fn long(addr: u32) -> Self {
        Operand {
            addr: addr & 0xFF_FFFF,
            in_bank: false,
        }
    }

    pub fn next(self) -> u32 {
        if self.in_bank {
            (self.addr & 0xFF_0000) | (self.addr.wrapping_add(1) & 0xFFFF)
        } else {
            self.addr.wrapping_add(1) & 0xFF_FFFF
        }
    }
}

impl<B: Bus> W65C816<B> {
    /// A direct page operand's offset, and the cycle a D not on a page's
    /// start costs.
    pub(super) fn direct_offset(&mut self) -> u16 {
        let offset = self.fetch_byte() as u16;
        if self.d & 0xFF != 0 {
            self.io_last();
        }
        offset
    }

    /// D + `offset`, in bank 0: in emulation mode with D on a page's start,
    /// wrapping round in that page, as the 6502's zero page does.
    fn direct(&self, offset: u16) -> u32 {
        if self.emulation && self.d & 0xFF == 0 {
            (self.d | (offset & 0xFF)) as u32
        } else {
            self.d.wrapping_add(offset) as u32
        }
    }

    /// `base` + `index`, all 24 bits: the extra cycle taken, at the address
    /// with the low byte added and not carried, by a read only if it needs
    /// it (16-bit index or a page crossed), by a write or a read-modify-
    /// write always.
    fn indexed(&mut self, base: u32, index: u16, access: Access) -> u32 {
        let addr = (base + index as u32) & 0xFF_FFFF;
        if access != Access::Read || !self.status.index_8bit || (base ^ addr) & 0xFF_FF00 != 0 {
            self.io((base & 0xFF_FF00) | (addr & 0xFF));
        }
        addr
    }

    fn data_bank(&self, addr: u16) -> u32 {
        (self.dbr as u32) << 16 | addr as u32
    }

    /// The pointer at D + `offset`: its two bytes, as `direct` has them.
    fn direct_pointer(&mut self, offset: u16) -> u16 {
        let lo = self.read(self.direct(offset), VDA) as u16;
        let hi = self.read(self.direct(offset.wrapping_add(1)), VDA) as u16;
        hi << 8 | lo
    }

    /// The long pointer at D + `offset`: three bytes on from there, in
    /// bank 0, never wrapping in its page.
    fn direct_long_pointer(&mut self, offset: u16) -> u32 {
        let at = self.d.wrapping_add(offset);
        let lo = self.read(at as u32, VDA) as u32;
        let mid = self.read(at.wrapping_add(1) as u32, VDA) as u32;
        let bank = self.read(at.wrapping_add(2) as u32, VDA) as u32;
        bank << 16 | mid << 8 | lo
    }

    /// The operand's address, as `mode` finds it, for `access`.
    pub(super) fn operand(&mut self, mode: Mode, access: Access) -> Operand {
        match mode {
            Mode::Direct => {
                let offset = self.direct_offset();
                Operand::bank0(self.direct(offset))
            }
            Mode::DirectX | Mode::DirectY => {
                let offset = self.direct_offset();
                self.io_last();
                let index = if let Mode::DirectX = mode {
                    self.x
                } else {
                    self.y
                };
                Operand::bank0(self.direct(offset.wrapping_add(index)))
            }
            Mode::DirectIndirect => {
                let offset = self.direct_offset();
                let addr = self.direct_pointer(offset);
                Operand::long(self.data_bank(addr))
            }
            Mode::DirectIndirectX => {
                let offset = self.direct_offset();
                self.io_last();
                let addr = self.direct_pointer(offset.wrapping_add(self.x));
                Operand::long(self.data_bank(addr))
            }
            Mode::DirectIndirectY => {
                let offset = self.direct_offset();
                let base = self.direct_pointer(offset);
                let addr = self.indexed(self.data_bank(base), self.y, access);
                Operand::long(addr)
            }
            Mode::DirectIndirectLong => {
                let offset = self.direct_offset();
                Operand::long(self.direct_long_pointer(offset))
            }
            Mode::DirectIndirectLongY => {
                let offset = self.direct_offset();
                let base = self.direct_long_pointer(offset);
                Operand::long(base + self.y as u32)
            }
            Mode::StackRelative => {
                let offset = self.fetch_byte() as u16;
                self.io_last();
                Operand::bank0(self.sp.wrapping_add(offset) as u32)
            }
            Mode::StackRelativeIndirectY => {
                let offset = self.fetch_byte() as u16;
                self.io_last();
                let at = self.sp.wrapping_add(offset);
                let lo = self.read(at as u32, VDA) as u16;
                let hi = self.read(at.wrapping_add(1) as u32, VDA) as u16;
                self.io(at.wrapping_add(1) as u32);
                Operand::long(self.data_bank(hi << 8 | lo) + self.y as u32)
            }
            Mode::Absolute => {
                let addr = self.fetch_word();
                Operand::long(self.data_bank(addr))
            }
            Mode::AbsoluteX | Mode::AbsoluteY => {
                let base = self.fetch_word();
                let index = if let Mode::AbsoluteX = mode {
                    self.x
                } else {
                    self.y
                };
                let addr = self.indexed(self.data_bank(base), index, access);
                Operand::long(addr)
            }
            Mode::AbsoluteLong | Mode::AbsoluteLongX => {
                let addr = self.fetch_word() as u32;
                let bank = self.fetch_byte() as u32;
                let index = if let Mode::AbsoluteLongX = mode {
                    self.x
                } else {
                    0
                };
                Operand::long((bank << 16 | addr) + index as u32)
            }
            _ => unreachable!("{mode:?} has no data address"),
        }
    }

    fn read_data(&mut self, at: Operand, wide: bool) -> u16 {
        let lo = self.read(at.addr, VDA) as u16;
        if !wide {
            return lo;
        }
        let hi = self.read(at.next(), VDA) as u16;
        hi << 8 | lo
    }

    fn write_data(&mut self, at: Operand, value: u16, wide: bool) {
        self.write(at.addr, value as u8, VDA);
        if wide {
            self.write(at.next(), (value >> 8) as u8, VDA);
        }
    }

    /// An operand, as wide as `wide` has it: from the instruction, or at
    /// its address.
    pub(super) fn load(&mut self, mode: Mode, wide: bool) -> u16 {
        if let Mode::Immediate = mode {
            let lo = self.fetch_byte() as u16;
            if !wide {
                return lo;
            }
            let hi = self.fetch_byte() as u16;
            return hi << 8 | lo;
        }
        let at = self.operand(mode, Access::Read);
        self.read_data(at, wide)
    }

    pub(super) fn store(&mut self, mode: Mode, value: u16, wide: bool) {
        let at = self.operand(mode, Access::Write);
        self.write_data(at, value, wide);
    }
}
