//! The WDC 65C816 (W65C816S): the 65C02's successor, with 16-bit A, X, Y,
//! S and D, a 24-bit address (PBR the program's bank, DBR the data's),
//! and an emulation mode (E) in which it starts and runs 6502 code. Each
//! cycle as WDC's datasheet has it (Table 5-7, its addressing modes'
//! cycles, and its notes), every one an access on the bus, its internal
//! ones too, with what its pins say of it (`Signals`): checked against
//! Tom Harte's 65816 tests, each instruction's bus cycle by cycle.
//!
//! Its own core, not one of the 6502's variants: its registers are 16
//! bits, and the 6502's machines pay nothing for them.

#[cfg(test)]
mod tests {
    mod dormann;
    mod harte;
}

use crate::cpu::DEFAULT_CLOCK_HZ;
use crate::cpu::bus::{Bus, Signals};
use serde::{Deserialize, Serialize};

// P's bits. In emulation mode M and X are always 1; X's bit is the B the
// 6502 pushes, 0 for a hardware interrupt.
const CARRY: u8 = 0x01;
const ZERO: u8 = 0x02;
const IRQ_DISABLE: u8 = 0x04;
const DECIMAL: u8 = 0x08;
const INDEX_8: u8 = 0x10;
const MEMORY_8: u8 = 0x20;
const OVERFLOW: u8 = 0x40;
const NEGATIVE: u8 = 0x80;

const VDA: u8 = Signals::VDA;
const VPA: u8 = Signals::VPA;
const VPB: u8 = Signals::VPB;
const ML: u8 = Signals::ML;

/// The vectors, native and emulation mode's: in bank 0.
const COP: (u16, u16) = (0xFFE4, 0xFFF4);
const BRK: (u16, u16) = (0xFFE6, 0xFFFE);
const ABORT: (u16, u16) = (0xFFE8, 0xFFF8);
const NMI: (u16, u16) = (0xFFEA, 0xFFFA);
const IRQ: (u16, u16) = (0xFFEE, 0xFFFE);
const RESET: u16 = 0xFFFC;

/// Where an instruction's operand is: its addressing mode.
#[derive(Clone, Copy)]
enum Mode {
    Immediate,
    Direct,
    DirectX,
    DirectY,
    DirectIndirect,
    DirectIndirectX,
    DirectIndirectY,
    DirectIndirectLong,
    DirectIndirectLongY,
    Stack,
    StackIndirectY,
    Absolute,
    AbsoluteX,
    AbsoluteY,
    Long,
    LongX,
}

/// What's done at the address: an indexed address's extra cycle is taken
/// by a read only if it's needed, by the others always.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Read,
    Write,
    Modify,
}

/// An operand's address; and whether its next byte is in the same bank,
/// wrapping round in it (the direct page's and the stack's, in bank 0),
/// or the next of all 24 bits (an absolute address's, into the next bank).
#[derive(Clone, Copy)]
struct Operand {
    addr: u32,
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

    fn next(self) -> u32 {
        if self.in_bank {
            (self.addr & 0xFF_0000) | (self.addr.wrapping_add(1) & 0xFFFF)
        } else {
            self.addr.wrapping_add(1) & 0xFF_FFFF
        }
    }
}

#[derive(Clone, Copy)]
enum Alu {
    Ora,
    And,
    Eor,
    Adc,
    Lda,
    Cmp,
    Sbc,
}

#[derive(Clone, Copy)]
enum Modify {
    Asl,
    Lsr,
    Rol,
    Ror,
    Inc,
    Dec,
    Tsb,
    Trb,
}

/// The registers as an instruction found them: what an abort puts back.
#[derive(Clone, Copy)]
struct Registers {
    pc: u16,
    pbr: u8,
    dbr: u8,
    a: u16,
    x: u16,
    y: u16,
    s: u16,
    d: u16,
    p: u8,
    e: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CPU816<B: Bus> {
    pub pc: u16,
    /// The program's bank, and the data's.
    pub pbr: u8,
    pub dbr: u8,
    /// C: A in its low byte, B in its high; 8 bits of it A while M is 1.
    pub a: u16,
    /// 8 bits while X is 1, their high bytes 0.
    pub x: u16,
    pub y: u16,
    /// In emulation mode in page 1, its high byte $01.
    pub s: u16,
    /// The direct page's base.
    pub d: u16,
    pub p: u8,
    /// Emulation mode.
    pub e: bool,
    pub memory: B,
    pub irq: bool,
    pub nmi: bool,
    nmi_line: bool,
    irq_seen: bool,
    in_reset: bool,
    waiting: bool,
    stopped: bool,
    aborted: bool,
    pub clock: u32,
    pub clock_hz: u32,
}

impl<B: Bus> CPU816<B> {
    /// The CPU wired to `memory`; at power-on, in emulation mode.
    pub fn with_bus(memory: B) -> Self {
        CPU816 {
            pc: 0,
            pbr: 0,
            dbr: 0,
            a: 0,
            x: 0,
            y: 0,
            s: 0x0100,
            d: 0,
            p: MEMORY_8 | INDEX_8 | IRQ_DISABLE,
            e: true,
            memory,
            irq: false,
            nmi: false,
            nmi_line: false,
            irq_seen: false,
            in_reset: false,
            waiting: false,
            stopped: false,
            aborted: false,
            clock: 0,
            clock_hz: DEFAULT_CLOCK_HZ,
        }
    }

    /// Reset: emulation mode, M and X 1, X's and Y's high bytes 0, S in
    /// page 1, D 0, the banks 0, I set and D clear, as the datasheet has
    /// it; A and the rest as they were. Its cycles as an interrupt's, but
    /// with RWB high on all of them, the stack read, not written; then the
    /// reset vector.
    pub fn reset(&mut self) {
        self.e = true;
        self.p = (self.p | MEMORY_8 | INDEX_8 | IRQ_DISABLE) & !DECIMAL;
        self.x &= 0xFF;
        self.y &= 0xFF;
        self.s = 0x0100 | (self.s & 0xFF);
        self.d = 0;
        self.dbr = 0;
        self.pbr = 0;
        let at = self.pc as u32;
        self.io(at);
        self.io(at);
        for _ in 0..3 {
            self.io(self.s as u32);
            self.s = 0x0100 | (self.s.wrapping_sub(1) & 0xFF);
        }
        self.pc = self.vector(RESET);
        self.waiting = false;
        self.stopped = false;
        self.aborted = false;
    }

    /// A frame: run, as fast as it goes, until the machine hands the run
    /// loop back as the frame ends. Its host keeps it to time.
    pub fn run_frame(&mut self) {
        while !self.memory.hand_back() {
            self.run_step();
        }
    }

    /// Run for `cycles` cycles, at least: an instruction once begun runs
    /// all its cycles.
    pub fn run(&mut self, cycles: u32) {
        let end = self.clock.wrapping_add(cycles);
        while (end.wrapping_sub(self.clock) as i32) > 0 {
            self.run_step();
        }
    }

    /// What's next: an instruction and its interrupt, or a cycle of
    /// waiting, held in reset or stopped.
    fn run_step(&mut self) {
        if self.memory.reset_held() {
            self.io(self.pbr_pc());
            self.in_reset = true;
        } else if self.in_reset {
            self.in_reset = false;
            self.reset();
        } else if self.stopped {
            self.tick();
        } else if self.waiting {
            self.wait_cycle();
        } else {
            self.step();
        }
    }

    /// A cycle at WAI: still waiting, or an interrupt come: an NMI taken;
    /// an IRQ taken unless I is set, and then the next instruction.
    fn wait_cycle(&mut self) {
        if self.nmi {
            self.waiting = false;
            self.nmi = false;
            self.hardware_interrupt(NMI);
        } else if self.irq || self.memory.irq() {
            self.waiting = false;
            if self.p & IRQ_DISABLE == 0 {
                self.hardware_interrupt(IRQ);
            }
        } else {
            self.tick();
        }
    }

    /// An instruction, and the interrupt after it, if one is due: an
    /// abort's first.
    fn step(&mut self) {
        let i_before = self.p & IRQ_DISABLE != 0;
        self.memory.between_instructions(i_before);
        if self.p & (MEMORY_8 | INDEX_8) == MEMORY_8 | INDEX_8
            && self.memory.traps(self.pc)
            && self.trap()
        {
            return;
        }

        let before = self.registers();
        let opcode = self.read(self.pbr_pc(), VDA | VPA);
        self.pc = self.pc.wrapping_add(1);
        self.exec(opcode);

        if self.aborted {
            self.aborted = false;
            self.restore(before);
            self.waiting = false;
            self.stopped = false;
            self.hardware_interrupt(ABORT);
            return;
        }
        if self.waiting || self.stopped {
            return;
        }

        // I as it was before CLI, SEI, PLP, REP and SEP: what they change
        // counts from the next instruction. BRK and COP look at none, their
        // handler's first instruction run first.
        let masked = match opcode {
            0x00 | 0x02 => return,
            0x58 | 0x78 | 0x28 | 0xC2 | 0xE2 => i_before,
            _ => self.p & IRQ_DISABLE != 0,
        };
        if self.nmi {
            self.nmi = false;
            self.hardware_interrupt(NMI);
        } else if self.irq_seen && !masked {
            self.hardware_interrupt(IRQ);
        }
    }

    /// The routine at PC done by the machine, if it does it (`Bus::trap`),
    /// with A, X and Y 8 bits, as a 6502's routine has them (in emulation
    /// mode, or native with M and X 1, as the X16's KERNAL is to be
    /// called): its registers as it leaves them, B kept, and returned from
    /// as RTS returns, in RTS's 6 cycles.
    fn trap(&mut self) -> bool {
        let mut registers = crate::cpu::bus::Registers {
            pc: self.pc,
            a: self.a as u8,
            x: self.x as u8,
            y: self.y as u8,
            carry: self.p & CARRY != 0,
            zero: self.p & ZERO != 0,
        };
        if !self.memory.trap(&mut registers) {
            return false;
        }
        self.a = (self.a & 0xFF00) | registers.a as u16;
        self.x = registers.x as u16;
        self.y = registers.y as u16;
        self.flag(CARRY, registers.carry);
        self.flag(ZERO, registers.zero);
        for _ in 0..4 {
            self.tick();
        }
        let lo = self.pull() as u16;
        let hi = self.pull() as u16;
        self.pc = (hi << 8 | lo).wrapping_add(1);
        true
    }

    fn registers(&self) -> Registers {
        Registers {
            pc: self.pc,
            pbr: self.pbr,
            dbr: self.dbr,
            a: self.a,
            x: self.x,
            y: self.y,
            s: self.s,
            d: self.d,
            p: self.p,
            e: self.e,
        }
    }

    fn restore(&mut self, r: Registers) {
        (self.pc, self.pbr, self.dbr) = (r.pc, r.pbr, r.dbr);
        (self.a, self.x, self.y, self.s, self.d) = (r.a, r.x, r.y, r.s, r.d);
        (self.p, self.e) = (r.p, r.e);
    }

    // The bus.

    /// A cycle: the clock, the machine's chips; the interrupt lines and
    /// ABORTB sampled, NMI for its edge, IRQ for its level.
    fn tick(&mut self) {
        self.clock = self.clock.wrapping_add(1);
        self.memory.tick();
        self.clock = self.clock.wrapping_add(self.memory.stolen());
        let nmi_line = self.memory.nmi();
        self.nmi |= nmi_line && !self.nmi_line;
        self.nmi_line = nmi_line;
        self.irq_seen = self.irq || self.memory.irq();
        self.aborted |= self.memory.abort();
    }

    /// `pins` with E, M and X as they are.
    fn signals(&self, pins: u8) -> Signals {
        let mut signals = pins;
        if self.e {
            signals |= Signals::E;
        }
        if self.p & MEMORY_8 != 0 {
            signals |= Signals::M;
        }
        if self.p & INDEX_8 != 0 {
            signals |= Signals::X;
        }
        Signals(signals)
    }

    /// A read, a cycle. Unless the machine holds RDY, for a DMA of its own:
    /// then this cycle's read is thrown away, the DMA has its cycles, and
    /// the read is made again on one of its own.
    fn read(&mut self, addr: u32, pins: u8) -> u8 {
        let addr = addr & 0xFF_FFFF;
        self.tick();
        if self.memory.halt(addr as u16) {
            self.memory.read_long(addr, self.signals(pins));
            while self.memory.halt(addr as u16) {
                self.tick();
            }
            self.tick();
        }
        self.memory.read_long(addr, self.signals(pins))
    }

    fn write(&mut self, addr: u32, value: u8, pins: u8) {
        self.tick();
        self.memory
            .write_long(addr & 0xFF_FFFF, value, self.signals(pins));
    }

    /// An internal cycle: VDA and VPA low, RWB high, at `addr`.
    fn io(&mut self, addr: u32) {
        self.read(addr, 0);
    }

    fn pbr_pc(&self) -> u32 {
        (self.pbr as u32) << 16 | self.pc as u32
    }

    /// An internal cycle at the instruction's last byte, as it is after
    /// one's fetched.
    fn io_last(&mut self) {
        let at = (self.pbr as u32) << 16 | self.pc.wrapping_sub(1) as u32;
        self.io(at);
    }

    /// An implied instruction's internal cycle, at the byte after it.
    fn idle(&mut self) {
        self.io(self.pbr_pc());
    }

    /// A byte of the instruction's: VPA, PC on, in its bank.
    fn fetch(&mut self) -> u8 {
        let byte = self.read(self.pbr_pc(), VPA);
        self.pc = self.pc.wrapping_add(1);
        byte
    }

    fn fetch_word(&mut self) -> u16 {
        let lo = self.fetch() as u16;
        let hi = self.fetch() as u16;
        hi << 8 | lo
    }

    /// The vector at `vector`, in bank 0, read with VPB low.
    fn vector(&mut self, vector: u16) -> u16 {
        self.memory.vector_pull(true);
        let lo = self.read(vector as u32, VDA | VPB) as u16;
        let hi = self.read(vector.wrapping_add(1) as u32, VDA | VPB) as u16;
        self.memory.vector_pull(false);
        hi << 8 | lo
    }

    // The stack, in bank 0. The 6502's instructions keep it in page 1 in
    // emulation mode; the 816's own (JSL, JSR (a,x), PEA, PEI, PER, PHD,
    // PLD and RTL) go past it, S back in page 1 after (datasheet 7.1).

    fn push(&mut self, value: u8) {
        self.write(self.s as u32, value, VDA);
        self.s = if self.e {
            0x0100 | (self.s.wrapping_sub(1) & 0xFF)
        } else {
            self.s.wrapping_sub(1)
        };
    }

    fn pull(&mut self) -> u8 {
        self.s = if self.e {
            0x0100 | (self.s.wrapping_add(1) & 0xFF)
        } else {
            self.s.wrapping_add(1)
        };
        self.read(self.s as u32, VDA)
    }

    fn push_new(&mut self, value: u8) {
        self.write(self.s as u32, value, VDA);
        self.s = self.s.wrapping_sub(1);
    }

    fn pull_new(&mut self) -> u8 {
        self.s = self.s.wrapping_add(1);
        self.read(self.s as u32, VDA)
    }

    fn stack_in_page_1(&mut self) {
        if self.e {
            self.s = 0x0100 | (self.s & 0xFF);
        }
    }

    // The flags.

    fn m8(&self) -> bool {
        self.p & MEMORY_8 != 0
    }

    fn x8(&self) -> bool {
        self.p & INDEX_8 != 0
    }

    fn flag(&mut self, bit: u8, on: bool) {
        if on {
            self.p |= bit;
        } else {
            self.p &= !bit;
        }
    }

    fn nz(&mut self, value: u16, wide: bool) {
        if wide {
            self.flag(NEGATIVE, value & 0x8000 != 0);
            self.flag(ZERO, value == 0);
        } else {
            self.flag(NEGATIVE, value & 0x80 != 0);
            self.flag(ZERO, value & 0xFF == 0);
        }
    }

    /// P set: in emulation mode M and X stay 1; X 1, X's and Y's high
    /// bytes are 0.
    fn set_p(&mut self, value: u8) {
        self.p = if self.e {
            value | MEMORY_8 | INDEX_8
        } else {
            value
        };
        if self.x8() {
            self.x &= 0xFF;
            self.y &= 0xFF;
        }
    }

    /// A set, as wide as M has it, B kept while it's 8 bits; N and Z.
    fn set_a(&mut self, value: u16) {
        if self.m8() {
            self.a = (self.a & 0xFF00) | (value & 0xFF);
            self.nz(value, false);
        } else {
            self.a = value;
            self.nz(value, true);
        }
    }

    fn set_x(&mut self, value: u16) {
        self.x = if self.x8() { value & 0xFF } else { value };
        self.nz(self.x, !self.x8());
    }

    fn set_y(&mut self, value: u16) {
        self.y = if self.x8() { value & 0xFF } else { value };
        self.nz(self.y, !self.x8());
    }

    // Addressing.

    /// A direct page operand's offset, and the cycle a D not on a page's
    /// start costs.
    fn direct_offset(&mut self) -> u16 {
        let offset = self.fetch() as u16;
        if self.d & 0xFF != 0 {
            self.io_last();
        }
        offset
    }

    /// D + `offset`, in bank 0: in emulation mode with D on a page's start,
    /// wrapping round in that page, as the 6502's zero page does.
    fn direct(&self, offset: u16) -> u32 {
        if self.e && self.d & 0xFF == 0 {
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
        if access != Access::Read || !self.x8() || (base ^ addr) & 0xFF_FF00 != 0 {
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

    fn operand(&mut self, mode: Mode, access: Access) -> Operand {
        match mode {
            Mode::Immediate => unreachable!("an immediate operand has no address"),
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
            Mode::Stack => {
                let offset = self.fetch() as u16;
                self.io_last();
                Operand::bank0(self.s.wrapping_add(offset) as u32)
            }
            Mode::StackIndirectY => {
                let offset = self.fetch() as u16;
                self.io_last();
                let at = self.s.wrapping_add(offset);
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
            Mode::Long | Mode::LongX => {
                let addr = self.fetch_word() as u32;
                let bank = self.fetch() as u32;
                let index = if let Mode::LongX = mode { self.x } else { 0 };
                Operand::long((bank << 16 | addr) + index as u32)
            }
        }
    }

    // Data.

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
    fn load(&mut self, mode: Mode, wide: bool) -> u16 {
        if let Mode::Immediate = mode {
            let lo = self.fetch() as u16;
            if !wide {
                return lo;
            }
            let hi = self.fetch() as u16;
            return hi << 8 | lo;
        }
        let at = self.operand(mode, Access::Read);
        self.read_data(at, wide)
    }

    fn store(&mut self, mode: Mode, value: u16, wide: bool) {
        let at = self.operand(mode, Access::Write);
        self.write_data(at, value, wide);
    }

    // The instructions.

    fn exec(&mut self, opcode: u8) {
        use Mode::*;
        match opcode {
            0x00 => self.software_interrupt(BRK),
            0x02 => self.software_interrupt(COP),
            0x04 => self.modify(Modify::Tsb, Direct),
            0x06 => self.modify(Modify::Asl, Direct),
            0x08 => {
                self.idle();
                self.push(self.p);
            }
            0x0A => self.modify_a(Modify::Asl),
            0x0B => {
                self.idle();
                self.push_new((self.d >> 8) as u8);
                self.push_new(self.d as u8);
                self.stack_in_page_1();
            }
            0x0C => self.modify(Modify::Tsb, Absolute),
            0x0E => self.modify(Modify::Asl, Absolute),
            0x10 => self.branch(self.p & NEGATIVE == 0),
            0x14 => self.modify(Modify::Trb, Direct),
            0x16 => self.modify(Modify::Asl, DirectX),
            0x18 => self.implied(|cpu| cpu.flag(CARRY, false)),
            0x1A => self.modify_a(Modify::Inc),
            0x1B => self.implied(|cpu| {
                cpu.s = if cpu.e {
                    0x0100 | (cpu.a & 0xFF)
                } else {
                    cpu.a
                };
            }),
            0x1C => self.modify(Modify::Trb, Absolute),
            0x1E => self.modify(Modify::Asl, AbsoluteX),
            0x20 => {
                let target = self.fetch_word();
                self.io_last();
                let back = self.pc.wrapping_sub(1);
                self.push((back >> 8) as u8);
                self.push(back as u8);
                self.pc = target;
            }
            0x22 => {
                let target = self.fetch_word();
                self.push_new(self.pbr);
                self.io(self.s.wrapping_add(1) as u32);
                let bank = self.fetch();
                let back = self.pc.wrapping_sub(1);
                self.push_new((back >> 8) as u8);
                self.push_new(back as u8);
                self.stack_in_page_1();
                self.pbr = bank;
                self.pc = target;
            }
            0x24 => self.bit(Direct),
            0x26 => self.modify(Modify::Rol, Direct),
            0x28 => {
                self.idle();
                self.idle();
                let p = self.pull();
                self.set_p(p);
            }
            0x2A => self.modify_a(Modify::Rol),
            0x2B => {
                self.idle();
                self.idle();
                let lo = self.pull_new() as u16;
                let hi = self.pull_new() as u16;
                self.stack_in_page_1();
                self.d = hi << 8 | lo;
                self.nz(self.d, true);
            }
            0x2C => self.bit(Absolute),
            0x2E => self.modify(Modify::Rol, Absolute),
            0x30 => self.branch(self.p & NEGATIVE != 0),
            0x34 => self.bit(DirectX),
            0x36 => self.modify(Modify::Rol, DirectX),
            0x38 => self.implied(|cpu| cpu.flag(CARRY, true)),
            0x3A => self.modify_a(Modify::Dec),
            0x3B => self.implied(|cpu| {
                cpu.a = cpu.s;
                cpu.nz(cpu.a, true);
            }),
            0x3C => self.bit(AbsoluteX),
            0x3E => self.modify(Modify::Rol, AbsoluteX),
            0x40 => {
                // P pulled first, but taken at the end, as note 3 has the
                // status updated on the last cycle: M and X on the pins
                // till then as they were.
                self.idle();
                self.idle();
                let p = self.pull();
                let lo = self.pull() as u16;
                let hi = self.pull() as u16;
                self.pc = hi << 8 | lo;
                if !self.e {
                    self.pbr = self.pull();
                }
                self.set_p(p);
            }
            0x42 => {
                // WDM: its second byte skipped, not fetched.
                self.idle();
                self.pc = self.pc.wrapping_add(1);
            }
            0x44 => self.block_move(false),
            0x46 => self.modify(Modify::Lsr, Direct),
            0x48 => {
                self.idle();
                if !self.m8() {
                    self.push((self.a >> 8) as u8);
                }
                self.push(self.a as u8);
            }
            0x4A => self.modify_a(Modify::Lsr),
            0x4B => {
                self.idle();
                self.push(self.pbr);
            }
            0x4C => self.pc = self.fetch_word(),
            0x4E => self.modify(Modify::Lsr, Absolute),
            0x50 => self.branch(self.p & OVERFLOW == 0),
            0x54 => self.block_move(true),
            0x56 => self.modify(Modify::Lsr, DirectX),
            0x58 => self.implied(|cpu| cpu.flag(IRQ_DISABLE, false)),
            0x5A => self.push_index(self.y),
            0x5B => self.implied(|cpu| {
                cpu.d = cpu.a;
                cpu.nz(cpu.d, true);
            }),
            0x5C => {
                let target = self.fetch_word();
                self.pbr = self.fetch();
                self.pc = target;
            }
            0x5E => self.modify(Modify::Lsr, AbsoluteX),
            0x60 => {
                self.idle();
                self.idle();
                let lo = self.pull() as u16;
                let hi = self.pull() as u16;
                self.io(self.s as u32);
                self.pc = (hi << 8 | lo).wrapping_add(1);
            }
            0x62 => {
                let offset = self.fetch_word();
                self.io_last();
                let value = self.pc.wrapping_add(offset);
                self.push_new((value >> 8) as u8);
                self.push_new(value as u8);
                self.stack_in_page_1();
            }
            0x64 => self.store(Direct, 0, !self.m8()),
            0x66 => self.modify(Modify::Ror, Direct),
            0x68 => {
                self.idle();
                self.idle();
                let lo = self.pull() as u16;
                let value = if self.m8() {
                    lo
                } else {
                    (self.pull() as u16) << 8 | lo
                };
                self.set_a(value);
            }
            0x6A => self.modify_a(Modify::Ror),
            0x6B => {
                self.idle();
                self.idle();
                let lo = self.pull_new() as u16;
                let hi = self.pull_new() as u16;
                self.pbr = self.pull_new();
                self.stack_in_page_1();
                self.pc = (hi << 8 | lo).wrapping_add(1);
            }
            0x6C => {
                let at = self.fetch_word();
                let lo = self.read(at as u32, VDA) as u16;
                let hi = self.read(at.wrapping_add(1) as u32, VDA) as u16;
                self.pc = hi << 8 | lo;
            }
            0x6E => self.modify(Modify::Ror, Absolute),
            0x70 => self.branch(self.p & OVERFLOW != 0),
            0x74 => self.store(DirectX, 0, !self.m8()),
            0x76 => self.modify(Modify::Ror, DirectX),
            0x78 => self.implied(|cpu| cpu.flag(IRQ_DISABLE, true)),
            0x7A => self.pull_index(false),
            0x7B => self.implied(|cpu| {
                cpu.a = cpu.d;
                cpu.nz(cpu.a, true);
            }),
            0x7C => {
                let base = self.fetch_word();
                self.io_last();
                self.pc = self.program_pointer(base.wrapping_add(self.x));
            }
            0x7E => self.modify(Modify::Ror, AbsoluteX),
            0x80 => self.branch(true),
            0x82 => {
                let offset = self.fetch_word();
                self.io_last();
                self.pc = self.pc.wrapping_add(offset);
            }
            0x84 => self.store(Direct, self.y, !self.x8()),
            0x86 => self.store(Direct, self.x, !self.x8()),
            0x88 => self.implied(|cpu| cpu.set_y(cpu.y.wrapping_sub(1))),
            0x89 => {
                // BIT #: Z alone.
                let wide = !self.m8();
                let value = self.load(Immediate, wide);
                self.nz_and_zero(value, wide);
            }
            0x8A => self.implied(|cpu| cpu.set_a(cpu.x)),
            0x8B => {
                self.idle();
                self.push(self.dbr);
            }
            0x8C => self.store(Absolute, self.y, !self.x8()),
            0x8E => self.store(Absolute, self.x, !self.x8()),
            0x90 => self.branch(self.p & CARRY == 0),
            0x94 => self.store(DirectX, self.y, !self.x8()),
            0x96 => self.store(DirectY, self.x, !self.x8()),
            0x98 => self.implied(|cpu| cpu.set_a(cpu.y)),
            0x9A => self.implied(|cpu| {
                cpu.s = if cpu.e {
                    0x0100 | (cpu.x & 0xFF)
                } else {
                    cpu.x
                };
            }),
            0x9B => self.implied(|cpu| cpu.set_y(cpu.x)),
            0x9C => self.store(Absolute, 0, !self.m8()),
            0x9E => self.store(AbsoluteX, 0, !self.m8()),
            0xA0 => self.load_y(Immediate),
            0xA2 => self.load_x(Immediate),
            0xA4 => self.load_y(Direct),
            0xA6 => self.load_x(Direct),
            0xA8 => self.implied(|cpu| cpu.set_y(cpu.a)),
            0xAA => self.implied(|cpu| cpu.set_x(cpu.a)),
            0xAB => {
                self.idle();
                self.idle();
                self.dbr = self.pull();
                self.nz(self.dbr as u16, false);
            }
            0xAC => self.load_y(Absolute),
            0xAE => self.load_x(Absolute),
            0xB0 => self.branch(self.p & CARRY != 0),
            0xB4 => self.load_y(DirectX),
            0xB6 => self.load_x(DirectY),
            0xB8 => self.implied(|cpu| cpu.flag(OVERFLOW, false)),
            0xBA => self.implied(|cpu| cpu.set_x(cpu.s)),
            0xBB => self.implied(|cpu| cpu.set_x(cpu.y)),
            0xBC => self.load_y(AbsoluteX),
            0xBE => self.load_x(AbsoluteY),
            0xC0 => self.compare_index(self.y, Immediate),
            0xC2 => {
                let bits = self.fetch();
                self.io_last();
                self.set_p(self.p & !bits);
            }
            0xC4 => self.compare_index(self.y, Direct),
            0xC6 => self.modify(Modify::Dec, Direct),
            0xC8 => self.implied(|cpu| cpu.set_y(cpu.y.wrapping_add(1))),
            0xCA => self.implied(|cpu| cpu.set_x(cpu.x.wrapping_sub(1))),
            0xCB => {
                self.idle();
                self.idle();
                self.waiting = true;
            }
            0xCC => self.compare_index(self.y, Absolute),
            0xCE => self.modify(Modify::Dec, Absolute),
            0xD0 => self.branch(self.p & ZERO == 0),
            0xD4 => {
                let offset = self.direct_offset();
                let at = self.d.wrapping_add(offset);
                let lo = self.read(at as u32, VDA);
                let hi = self.read(at.wrapping_add(1) as u32, VDA);
                self.push_new(hi);
                self.push_new(lo);
                self.stack_in_page_1();
            }
            0xD6 => self.modify(Modify::Dec, DirectX),
            0xD8 => self.implied(|cpu| cpu.flag(DECIMAL, false)),
            0xDA => self.push_index(self.x),
            0xDB => {
                self.idle();
                self.idle();
                self.stopped = true;
            }
            0xDC => {
                let at = self.fetch_word();
                let lo = self.read(at as u32, VDA) as u16;
                let hi = self.read(at.wrapping_add(1) as u32, VDA) as u16;
                self.pbr = self.read(at.wrapping_add(2) as u32, VDA);
                self.pc = hi << 8 | lo;
            }
            0xDE => self.modify(Modify::Dec, AbsoluteX),
            0xE0 => self.compare_index(self.x, Immediate),
            0xE2 => {
                let bits = self.fetch();
                self.io_last();
                self.set_p(self.p | bits);
            }
            0xE4 => self.compare_index(self.x, Direct),
            0xE6 => self.modify(Modify::Inc, Direct),
            0xE8 => self.implied(|cpu| cpu.set_x(cpu.x.wrapping_add(1))),
            0xEA => self.idle(),
            0xEB => {
                self.idle();
                self.idle();
                self.a = self.a.swap_bytes();
                self.nz(self.a, false);
            }
            0xEC => self.compare_index(self.x, Absolute),
            0xEE => self.modify(Modify::Inc, Absolute),
            0xF0 => self.branch(self.p & ZERO != 0),
            0xF4 => {
                let value = self.fetch_word();
                self.push_new((value >> 8) as u8);
                self.push_new(value as u8);
                self.stack_in_page_1();
            }
            0xF6 => self.modify(Modify::Inc, DirectX),
            0xF8 => self.implied(|cpu| cpu.flag(DECIMAL, true)),
            0xFA => self.pull_index(true),
            0xFB => self.implied(|cpu| {
                let carry = cpu.p & CARRY != 0;
                cpu.flag(CARRY, cpu.e);
                cpu.e = carry;
                if cpu.e {
                    cpu.p |= MEMORY_8 | INDEX_8;
                    cpu.x &= 0xFF;
                    cpu.y &= 0xFF;
                    cpu.s = 0x0100 | (cpu.s & 0xFF);
                }
            }),
            0xFC => {
                let lo = self.fetch() as u16;
                let back = self.pc;
                self.push_new((back >> 8) as u8);
                self.push_new(back as u8);
                let hi = self.fetch() as u16;
                self.io_last();
                self.stack_in_page_1();
                self.pc = self.program_pointer((hi << 8 | lo).wrapping_add(self.x));
            }
            0xFE => self.modify(Modify::Inc, AbsoluteX),
            _ => self.group_one(opcode),
        }
    }

    /// The eight instructions of A and memory, in the opcodes ending in 1,
    /// 3, 5, 7, 9, D and F, and in 2 with the high nibble odd: ORA, AND,
    /// EOR, ADC, STA, LDA, CMP, SBC.
    fn group_one(&mut self, opcode: u8) {
        use Mode::*;
        let mode = match opcode & 0x1F {
            0x01 => DirectIndirectX,
            0x03 => Stack,
            0x05 => Direct,
            0x07 => DirectIndirectLong,
            0x09 => Immediate,
            0x0D => Absolute,
            0x0F => Long,
            0x11 => DirectIndirectY,
            0x12 => DirectIndirect,
            0x13 => StackIndirectY,
            0x15 => DirectX,
            0x17 => DirectIndirectLongY,
            0x19 => AbsoluteY,
            0x1D => AbsoluteX,
            0x1F => LongX,
            _ => unreachable!("opcode ${opcode:02X} isn't one of group one's"),
        };
        let wide = !self.m8();
        let alu = match opcode >> 5 {
            0 => Alu::Ora,
            1 => Alu::And,
            2 => Alu::Eor,
            3 => Alu::Adc,
            4 => return self.store(mode, self.a, wide),
            5 => Alu::Lda,
            6 => Alu::Cmp,
            _ => Alu::Sbc,
        };
        let value = self.load(mode, wide);
        let a = self.a;
        match alu {
            Alu::Ora => self.set_a(a | value),
            Alu::And => self.set_a(a & value),
            Alu::Eor => self.set_a(a ^ value),
            Alu::Adc => self.add(value, wide, false),
            Alu::Sbc => self.add(value, wide, true),
            Alu::Lda => self.set_a(value),
            Alu::Cmp => self.compare(a, value, wide),
        }
    }

    /// An implied instruction: its one internal cycle, then `operation`.
    fn implied(&mut self, operation: impl FnOnce(&mut Self)) {
        self.idle();
        operation(self);
    }

    fn load_x(&mut self, mode: Mode) {
        let value = self.load(mode, !self.x8());
        self.set_x(value);
    }

    fn load_y(&mut self, mode: Mode) {
        let value = self.load(mode, !self.x8());
        self.set_y(value);
    }

    fn compare_index(&mut self, register: u16, mode: Mode) {
        let wide = !self.x8();
        let value = self.load(mode, wide);
        self.compare(register, value, wide);
    }

    fn push_index(&mut self, value: u16) {
        self.idle();
        if !self.x8() {
            self.push((value >> 8) as u8);
        }
        self.push(value as u8);
    }

    fn pull_index(&mut self, x: bool) {
        self.idle();
        self.idle();
        let lo = self.pull() as u16;
        let value = if self.x8() {
            lo
        } else {
            (self.pull() as u16) << 8 | lo
        };
        if x {
            self.set_x(value);
        } else {
            self.set_y(value);
        }
    }

    /// JMP (a,x) and JSR (a,x)'s pointer, in the program's bank, read as
    /// the program is, with VPA.
    fn program_pointer(&mut self, at: u16) -> u16 {
        let bank = (self.pbr as u32) << 16;
        let lo = self.read(bank | at as u32, VPA) as u16;
        let hi = self.read(bank | at.wrapping_add(1) as u32, VPA) as u16;
        hi << 8 | lo
    }

    /// Z from A AND `value`, as wide as M has them.
    fn nz_and_zero(&mut self, value: u16, wide: bool) {
        let masked = if wide {
            self.a & value
        } else {
            self.a & value & 0xFF
        };
        self.flag(ZERO, masked == 0);
    }

    /// BIT, not immediate: N and V the operand's top two bits, Z from A
    /// AND it.
    fn bit(&mut self, mode: Mode) {
        let wide = !self.m8();
        let value = self.load(mode, wide);
        let top = if wide { 0x8000 } else { 0x80 };
        self.flag(NEGATIVE, value & top != 0);
        self.flag(OVERFLOW, value & (top >> 1) != 0);
        self.nz_and_zero(value, wide);
    }

    fn compare(&mut self, register: u16, value: u16, wide: bool) {
        let (register, value) = if wide {
            (register, value)
        } else {
            (register & 0xFF, value & 0xFF)
        };
        self.flag(CARRY, register >= value);
        self.nz(register.wrapping_sub(value), wide);
    }

    /// ADC, or SBC (`subtract`): the operand's complement added. In
    /// decimal mode a digit at a time, each corrected as it's carried out
    /// of; V from the result before the top digit's correction, N and Z
    /// from the result, as the 65C816 has them valid.
    fn add(&mut self, value: u16, wide: bool, subtract: bool) {
        let (mask, top, digits) = if wide {
            (0xFFFF_i32, 0x8000_i32, 4)
        } else {
            (0xFF, 0x80, 2)
        };
        let a = self.a as i32 & mask;
        let data = if subtract {
            !value as i32 & mask
        } else {
            value as i32 & mask
        };
        let mut carry = (self.p & CARRY) as i32;
        let decimal = self.p & DECIMAL != 0;
        let mut result;
        if !decimal {
            result = a + data + carry;
        } else {
            result = 0;
            for digit in 0..digits {
                let shift = 4 * digit;
                let below = (1 << shift) - 1;
                result = (a & (0xF << shift))
                    + (data & (0xF << shift))
                    + (carry << shift)
                    + (result & below);
                if digit < digits - 1 {
                    let full = (0xF << shift) | below;
                    if subtract {
                        if result <= full {
                            result -= 0x6 << shift;
                        }
                    } else if result > ((0x9 << shift) | below) {
                        result += 0x6 << shift;
                    }
                    carry = (result > full) as i32;
                }
            }
        }
        self.flag(OVERFLOW, !(a ^ data) & (a ^ result) & top != 0);
        if decimal {
            let shift = 4 * (digits - 1);
            if subtract {
                if result <= mask {
                    result -= 0x6 << shift;
                }
            } else if result > ((0x9 << shift) | ((1 << shift) - 1)) {
                result += 0x6 << shift;
            }
        }
        self.flag(CARRY, result > mask);
        self.set_a((result & mask) as u16);
    }

    fn shifted(&mut self, operation: Modify, value: u16, wide: bool) -> u16 {
        let (mask, top) = if wide { (0xFFFF, 0x8000) } else { (0xFF, 0x80) };
        let value = value & mask;
        let carry = self.p & CARRY != 0;
        let result = match operation {
            Modify::Asl => {
                self.flag(CARRY, value & top != 0);
                (value << 1) & mask
            }
            Modify::Lsr => {
                self.flag(CARRY, value & 1 != 0);
                value >> 1
            }
            Modify::Rol => {
                self.flag(CARRY, value & top != 0);
                ((value << 1) | carry as u16) & mask
            }
            Modify::Ror => {
                self.flag(CARRY, value & 1 != 0);
                (value >> 1) | if carry { top } else { 0 }
            }
            Modify::Inc => value.wrapping_add(1) & mask,
            Modify::Dec => value.wrapping_sub(1) & mask,
            Modify::Tsb | Modify::Trb => {
                let a = self.a & mask;
                self.flag(ZERO, value & a == 0);
                return if let Modify::Tsb = operation {
                    value | a
                } else {
                    value & !a
                };
            }
        };
        self.nz(result, wide);
        result
    }

    /// A read-modify-write, MLB low through it: the operand read; a cycle
    /// as it's changed, in emulation mode the operand written back as it
    /// was (note 17), else an internal one at the last byte read; the
    /// result written, its high byte first.
    fn modify(&mut self, operation: Modify, mode: Mode) {
        let wide = !self.m8();
        let at = self.operand(mode, Access::Modify);
        let lo = self.read(at.addr, VDA | ML);
        let high_at = at.next();
        let value = if wide {
            (self.read(high_at, VDA | ML) as u16) << 8 | lo as u16
        } else {
            lo as u16
        };
        if self.e {
            self.write(at.addr, lo, ML);
        } else {
            self.read(if wide { high_at } else { at.addr }, ML);
        }
        let result = self.shifted(operation, value, wide);
        if wide {
            self.write(high_at, (result >> 8) as u8, VDA | ML);
        }
        self.write(at.addr, result as u8, VDA | ML);
    }

    fn modify_a(&mut self, operation: Modify) {
        self.idle();
        let wide = !self.m8();
        let result = self.shifted(operation, self.a, wide);
        self.a = if wide {
            result
        } else {
            (self.a & 0xFF00) | result
        };
    }

    /// A branch: taken, a cycle more, at its offset; and in emulation mode
    /// another, if it's to another page.
    fn branch(&mut self, taken: bool) {
        let offset = self.fetch() as i8;
        if !taken {
            return;
        }
        let target = self.pc.wrapping_add(offset as u16);
        self.io_last();
        if self.e && (target ^ self.pc) & 0xFF00 != 0 {
            self.io_last();
        }
        self.pc = target;
    }

    /// MVN (`next`) or MVP: a byte from the source bank at X to the
    /// destination bank at Y, in 7 cycles, X and Y on or back a byte, A
    /// down one; and the instruction again, from its start, until A goes
    /// past 0. An interrupt can come between its bytes.
    fn block_move(&mut self, next: bool) {
        let destination = self.fetch() as u32;
        let source = self.fetch() as u32;
        self.dbr = destination as u8;
        let value = self.read(source << 16 | self.x as u32, VDA);
        let to = destination << 16 | self.y as u32;
        self.write(to, value, VDA);
        self.io(to);
        self.io(to);
        let step = if next { 1 } else { 0xFFFF };
        let mask = if self.x8() { 0xFF } else { 0xFFFF };
        self.x = self.x.wrapping_add(step) & mask;
        self.y = self.y.wrapping_add(step) & mask;
        self.a = self.a.wrapping_sub(1);
        if self.a != 0xFFFF {
            self.pc = self.pc.wrapping_sub(3);
        }
    }

    /// BRK or COP: the signature byte after it fetched, then the interrupt,
    /// the address after the signature pushed.
    fn software_interrupt(&mut self, vectors: (u16, u16)) {
        self.fetch();
        self.interrupt(vectors, true);
    }

    /// IRQ, NMI or ABORT, between instructions: the next instruction's
    /// opcode fetched and thrown away, an internal cycle, then the
    /// interrupt, the address of the next instruction pushed.
    fn hardware_interrupt(&mut self, vectors: (u16, u16)) {
        let at = self.pbr_pc();
        self.read(at, VDA | VPA);
        self.io(at);
        self.interrupt(vectors, false);
    }

    /// PBR pushed (not in emulation mode), then PC and P, P's B (X's bit)
    /// 0 in emulation mode for a hardware interrupt; I set and D clear, PBR
    /// 0, the vector.
    fn interrupt(&mut self, (native, emulation): (u16, u16), software: bool) {
        if !self.e {
            self.push(self.pbr);
        }
        self.push((self.pc >> 8) as u8);
        self.push(self.pc as u8);
        let p = if self.e && !software {
            self.p & !INDEX_8
        } else {
            self.p
        };
        self.push(p);
        self.p = (self.p | IRQ_DISABLE) & !DECIMAL;
        self.pbr = 0;
        self.pc = self.vector(if self.e { emulation } else { native });
    }
}
