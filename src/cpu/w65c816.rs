//! The WDC 65C816 (W65C816S): the 65C02's successor, with 16-bit A, X, Y,
//! S and D, a 24-bit address (PBR the program's bank, DBR the data's),
//! and an emulation mode (E) in which it starts and runs 6502 code. Each
//! cycle as WDC's datasheet has it (Table 5-7, its addressing modes'
//! cycles, and its notes), every one an access on the bus, its internal
//! ones too, with what its pins say of it (`Signals`): checked against
//! Tom Harte's 65816 tests, each instruction's bus cycle by cycle.

pub mod addressing;
pub mod instructions;

#[cfg(test)]
mod tests {
    mod dormann;
    mod harte;
}

use crate::cpu::Cpu;
use crate::cpu::bus::{Bus, Signals};
use crate::cpu::w65c816::addressing::{Access, Mode};
use crate::cpu::w65c816::instructions::op_codes::Opcode;
use crate::host::machine::Machine;
use serde::{Deserialize, Serialize};

const VDA: u8 = Signals::VDA;
const VPA: u8 = Signals::VPA;
const VPB: u8 = Signals::VPB;
const ML: u8 = Signals::ML;

/// The vectors, native mode's and emulation mode's: in bank 0.
pub(crate) const COP: (u16, u16) = (0xFFE4, 0xFFF4);
pub(crate) const BRK: (u16, u16) = (0xFFE6, 0xFFFE);
const ABORT: (u16, u16) = (0xFFE8, 0xFFF8);
const NMI: (u16, u16) = (0xFFEA, 0xFFFA);
const IRQ: (u16, u16) = (0xFFEE, 0xFFFE);
const RESET: u16 = 0xFFFC;

/// P: its flags. In emulation mode M and X are always 1; X's bit is the B
/// the 6502 pushes, 0 for a hardware interrupt.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusRegister {
    pub carry: bool,
    pub zero: bool,
    pub interrupt_disable: bool,
    pub decimal_mode: bool,
    /// X: X and Y 8 bits.
    pub index_8bit: bool,
    /// M: A and memory 8 bits.
    pub memory_8bit: bool,
    pub overflow: bool,
    pub negative: bool,
}

impl StatusRegister {
    pub fn to_byte(&self) -> u8 {
        (self.carry as u8)
            | ((self.zero as u8) << 1)
            | ((self.interrupt_disable as u8) << 2)
            | ((self.decimal_mode as u8) << 3)
            | ((self.index_8bit as u8) << 4)
            | ((self.memory_8bit as u8) << 5)
            | ((self.overflow as u8) << 6)
            | ((self.negative as u8) << 7)
    }

    pub fn from_byte(&mut self, value: u8) {
        self.carry = value & 0x01 != 0;
        self.zero = value & 0x02 != 0;
        self.interrupt_disable = value & 0x04 != 0;
        self.decimal_mode = value & 0x08 != 0;
        self.index_8bit = value & 0x10 != 0;
        self.memory_8bit = value & 0x20 != 0;
        self.overflow = value & 0x40 != 0;
        self.negative = value & 0x80 != 0;
    }
}

/// Its registers, as they are between instructions: what an abort puts
/// back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Registers {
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
    pub sp: u16,
    /// The direct page's base.
    pub d: u16,
    pub status: StatusRegister,
    pub emulation: bool,
}

/// Which 65C816 it is: WDC's W65C816S.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Variant {
    #[default]
    W65C816S,
}

impl Variant {
    /// As a command line or a setting names it: 65c816.
    pub fn parse(name: &str) -> Option<Variant> {
        match name {
            "65c816" => Some(Variant::W65C816S),
            _ => None,
        }
    }
}

/// The 65C816, wired to its bus: the machine around it.
#[derive(Clone, Serialize, Deserialize)]
pub struct W65C816<B: Bus> {
    pc: u16,
    pbr: u8,
    dbr: u8,
    a: u16,
    x: u16,
    y: u16,
    sp: u16,
    d: u16,
    status: StatusRegister,
    emulation: bool,
    memory: B,
    irq: bool,      // IRQ line: held by a device until it's served
    nmi: bool,      // NMI: an edge, taken once
    nmi_line: bool, // the machine's NMI line, as last sampled
    irq_seen: bool, // its IRQ line, as last sampled: what's polled
    in_reset: bool, // held in reset: resets when RESET is let go
    waiting: bool,  // at WAI, for an interrupt
    stopped: bool,  // at STP, until reset
    aborted: bool,  // ABORTB pulled during the instruction
    clock: u32,
    clock_hz: u32,
    variant: Variant,
}

impl<B: Bus> Cpu for W65C816<B> {
    type Bus = B;
    type Variant = Variant;
    type Registers = Registers;

    /// In emulation mode, M, X and I 1.
    fn with_bus(memory: B, variant: Variant, clock_hz: u32) -> Self {
        W65C816 {
            pc: 0,
            pbr: 0,
            dbr: 0,
            a: 0,
            x: 0,
            y: 0,
            sp: 0x0100,
            d: 0,
            status: StatusRegister {
                memory_8bit: true,
                index_8bit: true,
                interrupt_disable: true,
                ..StatusRegister::default()
            },
            emulation: true,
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
            clock_hz,
            variant,
        }
    }

    /// Reset: emulation mode, M and X 1, X's and Y's high bytes 0, S in
    /// page 1, D 0, the banks 0, I set and D clear, as the datasheet has
    /// it; A and the rest as they were. Its cycles as an interrupt's, but
    /// with RWB high on all of them, the stack read, not written; then the
    /// reset vector.
    fn reset(&mut self) {
        self.emulation = true;
        self.status.memory_8bit = true;
        self.status.index_8bit = true;
        self.status.interrupt_disable = true;
        self.status.decimal_mode = false;
        self.x &= 0xFF;
        self.y &= 0xFF;
        self.sp = 0x0100 | (self.sp & 0xFF);
        self.d = 0;
        self.dbr = 0;
        self.pbr = 0;
        let at = self.pc as u32;
        self.io(at);
        self.io(at);
        for _ in 0..3 {
            self.io(self.sp as u32);
            self.sp = 0x0100 | (self.sp.wrapping_sub(1) & 0xFF);
        }
        self.pc = self.vector(RESET);
        self.waiting = false;
        self.stopped = false;
        self.aborted = false;
    }

    fn step(&mut self) {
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
            self.instruction();
        }
    }

    fn memory(&self) -> &B {
        &self.memory
    }

    fn memory_mut(&mut self) -> &mut B {
        &mut self.memory
    }

    fn variant(&self) -> Variant {
        self.variant
    }

    fn clock(&self) -> u32 {
        self.clock
    }

    fn clock_hz(&self) -> u32 {
        self.clock_hz
    }

    fn set_clock_hz(&mut self, clock_hz: u32) {
        self.clock_hz = clock_hz;
    }

    fn pc(&self) -> u32 {
        self.pbr_pc()
    }

    fn registers(&self) -> Registers {
        Registers {
            pc: self.pc,
            pbr: self.pbr,
            dbr: self.dbr,
            a: self.a,
            x: self.x,
            y: self.y,
            sp: self.sp,
            d: self.d,
            status: self.status,
            emulation: self.emulation,
        }
    }

    fn set_registers(&mut self, registers: Registers) {
        let Registers {
            pc,
            pbr,
            dbr,
            a,
            x,
            y,
            sp,
            d,
            status,
            emulation,
        } = registers;
        (self.pc, self.pbr, self.dbr) = (pc, pbr, dbr);
        (self.a, self.x, self.y, self.sp, self.d) = (a, x, y, sp, d);
        (self.status, self.emulation) = (status, emulation);
    }

    fn register_line(&self) -> String {
        format!(
            "PC {:02X}:{:04X} A{:04X} X{:04X} Y{:04X} S{:04X} D{:04X} B{:02X} P{:02X}{}",
            self.pbr,
            self.pc,
            self.a,
            self.x,
            self.y,
            self.sp,
            self.d,
            self.dbr,
            self.status.to_byte(),
            if self.emulation { " E" } else { "" }
        )
    }

    /// Its machine's, and that it's a 65C816: a 6502's state isn't one's.
    fn identity(&self) -> String
    where
        B: Machine,
    {
        format!("{}, 65C816", self.memory.identity())
    }
}

impl<B: Bus> W65C816<B> {
    /// A cycle at WAI: still waiting, or an interrupt come: an NMI taken;
    /// an IRQ taken unless I is set, and then the next instruction.
    fn wait_cycle(&mut self) {
        if self.nmi {
            self.waiting = false;
            self.nmi = false;
            self.hardware_interrupt(NMI);
        } else if self.irq || self.memory.irq() {
            self.waiting = false;
            if !self.status.interrupt_disable {
                self.hardware_interrupt(IRQ);
            }
        } else {
            self.tick();
        }
    }

    /// An instruction, and the interrupt after it, if one is due: an
    /// abort's first.
    fn instruction(&mut self) {
        let i_before = self.status.interrupt_disable;
        self.memory.between_instructions(i_before);
        if self.status.memory_8bit
            && self.status.index_8bit
            && self.memory.traps(self.pc)
            && self.trap()
        {
            return;
        }

        let before = self.registers();
        let byte = self.read(self.pbr_pc(), VDA | VPA);
        self.pc = self.pc.wrapping_add(1);
        let (opcode, mode) = Opcode::decode(byte);
        self.exec_opcode(opcode, mode);

        if self.aborted {
            self.aborted = false;
            self.set_registers(before);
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
            Opcode::BRK | Opcode::COP => return,
            Opcode::CLI | Opcode::SEI | Opcode::PLP | Opcode::REP | Opcode::SEP => i_before,
            _ => self.status.interrupt_disable,
        };
        if self.nmi {
            self.nmi = false;
            self.hardware_interrupt(NMI);
        } else if self.irq_seen && !masked {
            self.hardware_interrupt(IRQ);
        }
    }

    /// One instruction, already fetched, its operand where `mode` has it.
    fn exec_opcode(&mut self, opcode: Opcode, mode: Mode) {
        match opcode {
            Opcode::ADC => self.adc(mode),
            Opcode::AND => self.and(mode),
            Opcode::ASL => self.asl(mode),
            Opcode::BCC => self.branch(!self.status.carry),
            Opcode::BCS => self.branch(self.status.carry),
            Opcode::BEQ => self.branch(self.status.zero),
            Opcode::BIT => self.bit(mode),
            Opcode::BMI => self.branch(self.status.negative),
            Opcode::BNE => self.branch(!self.status.zero),
            Opcode::BPL => self.branch(!self.status.negative),
            Opcode::BRA => self.branch(true),
            Opcode::BRK => self.brk(),
            Opcode::BRL => self.brl(),
            Opcode::BVC => self.branch(!self.status.overflow),
            Opcode::BVS => self.branch(self.status.overflow),
            Opcode::CLC => self.clc(),
            Opcode::CLD => self.cld(),
            Opcode::CLI => self.cli(),
            Opcode::CLV => self.clv(),
            Opcode::CMP => self.cmp(mode),
            Opcode::COP => self.cop(),
            Opcode::CPX => self.cpx(mode),
            Opcode::CPY => self.cpy(mode),
            Opcode::DEC => self.dec(mode),
            Opcode::DEX => self.dex(),
            Opcode::DEY => self.dey(),
            Opcode::EOR => self.eor(mode),
            Opcode::INC => self.inc(mode),
            Opcode::INX => self.inx(),
            Opcode::INY => self.iny(),
            Opcode::JML => self.jml(mode),
            Opcode::JMP => self.jmp(mode),
            Opcode::JSL => self.jsl(),
            Opcode::JSR => self.jsr(mode),
            Opcode::LDA => self.lda(mode),
            Opcode::LDX => self.ldx(mode),
            Opcode::LDY => self.ldy(mode),
            Opcode::LSR => self.lsr(mode),
            Opcode::MVN => self.mvn(),
            Opcode::MVP => self.mvp(),
            Opcode::NOP => self.nop(),
            Opcode::ORA => self.ora(mode),
            Opcode::PEA => self.pea(),
            Opcode::PEI => self.pei(),
            Opcode::PER => self.per(),
            Opcode::PHA => self.pha(),
            Opcode::PHB => self.phb(),
            Opcode::PHD => self.phd(),
            Opcode::PHK => self.phk(),
            Opcode::PHP => self.php(),
            Opcode::PHX => self.phx(),
            Opcode::PHY => self.phy(),
            Opcode::PLA => self.pla(),
            Opcode::PLB => self.plb(),
            Opcode::PLD => self.pld(),
            Opcode::PLP => self.plp(),
            Opcode::PLX => self.plx(),
            Opcode::PLY => self.ply(),
            Opcode::REP => self.rep(),
            Opcode::ROL => self.rol(mode),
            Opcode::ROR => self.ror(mode),
            Opcode::RTI => self.rti(),
            Opcode::RTL => self.rtl(),
            Opcode::RTS => self.rts(),
            Opcode::SBC => self.sbc(mode),
            Opcode::SEC => self.sec(),
            Opcode::SED => self.sed(),
            Opcode::SEI => self.sei(),
            Opcode::SEP => self.sep(),
            Opcode::STA => self.sta(mode),
            Opcode::STP => self.stp(),
            Opcode::STX => self.stx(mode),
            Opcode::STY => self.sty(mode),
            Opcode::STZ => self.stz(mode),
            Opcode::TAX => self.tax(),
            Opcode::TAY => self.tay(),
            Opcode::TCD => self.tcd(),
            Opcode::TCS => self.tcs(),
            Opcode::TDC => self.tdc(),
            Opcode::TRB => self.trb(mode),
            Opcode::TSB => self.tsb(mode),
            Opcode::TSC => self.tsc(),
            Opcode::TSX => self.tsx(),
            Opcode::TXA => self.txa(),
            Opcode::TXS => self.txs(),
            Opcode::TXY => self.txy(),
            Opcode::TYA => self.tya(),
            Opcode::TYX => self.tyx(),
            Opcode::WAI => self.wai(),
            Opcode::WDM => self.wdm(),
            Opcode::XBA => self.xba(),
            Opcode::XCE => self.xce(),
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
            carry: self.status.carry,
            zero: self.status.zero,
        };
        if !self.memory.trap(&mut registers) {
            return false;
        }
        self.a = (self.a & 0xFF00) | registers.a as u16;
        self.x = registers.x as u16;
        self.y = registers.y as u16;
        self.status.carry = registers.carry;
        self.status.zero = registers.zero;
        for _ in 0..4 {
            self.tick();
        }
        let lo = self.pop_byte() as u16;
        let hi = self.pop_byte() as u16;
        self.pc = (hi << 8 | lo).wrapping_add(1);
        true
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
        if self.emulation {
            signals |= Signals::E;
        }
        if self.status.memory_8bit {
            signals |= Signals::M;
        }
        if self.status.index_8bit {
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
    fn fetch_byte(&mut self) -> u8 {
        let byte = self.read(self.pbr_pc(), VPA);
        self.pc = self.pc.wrapping_add(1);
        byte
    }

    fn fetch_word(&mut self) -> u16 {
        let lo = self.fetch_byte() as u16;
        let hi = self.fetch_byte() as u16;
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

    fn push_byte(&mut self, value: u8) {
        self.write(self.sp as u32, value, VDA);
        self.sp = if self.emulation {
            0x0100 | (self.sp.wrapping_sub(1) & 0xFF)
        } else {
            self.sp.wrapping_sub(1)
        };
    }

    fn pop_byte(&mut self) -> u8 {
        self.sp = if self.emulation {
            0x0100 | (self.sp.wrapping_add(1) & 0xFF)
        } else {
            self.sp.wrapping_add(1)
        };
        self.read(self.sp as u32, VDA)
    }

    /// A push of the 816's own instructions', past page 1.
    fn push_byte_new(&mut self, value: u8) {
        self.write(self.sp as u32, value, VDA);
        self.sp = self.sp.wrapping_sub(1);
    }

    fn pop_byte_new(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        self.read(self.sp as u32, VDA)
    }

    /// S back in page 1, in emulation mode, after one of the 816's own.
    fn stack_in_page_1(&mut self) {
        if self.emulation {
            self.sp = 0x0100 | (self.sp & 0xFF);
        }
    }

    // The flags, and the registers as wide as they are.

    fn nz(&mut self, value: u16, wide: bool) {
        if wide {
            self.status.negative = value & 0x8000 != 0;
            self.status.zero = value == 0;
        } else {
            self.status.negative = value & 0x80 != 0;
            self.status.zero = value & 0xFF == 0;
        }
    }

    /// P set: in emulation mode M and X stay 1; X 1, X's and Y's high
    /// bytes are 0.
    fn set_p(&mut self, value: u8) {
        self.status.from_byte(value);
        if self.emulation {
            self.status.memory_8bit = true;
            self.status.index_8bit = true;
        }
        if self.status.index_8bit {
            self.x &= 0xFF;
            self.y &= 0xFF;
        }
    }

    /// A set, as wide as M has it, B kept while it's 8 bits; N and Z.
    fn set_a(&mut self, value: u16) {
        if self.status.memory_8bit {
            self.a = (self.a & 0xFF00) | (value & 0xFF);
            self.nz(value, false);
        } else {
            self.a = value;
            self.nz(value, true);
        }
    }

    fn set_x(&mut self, value: u16) {
        self.x = if self.status.index_8bit {
            value & 0xFF
        } else {
            value
        };
        self.nz(self.x, !self.status.index_8bit);
    }

    fn set_y(&mut self, value: u16) {
        self.y = if self.status.index_8bit {
            value & 0xFF
        } else {
            value
        };
        self.nz(self.y, !self.status.index_8bit);
    }

    /// S set from a transfer: in emulation mode in page 1.
    fn set_sp(&mut self, value: u16) {
        self.sp = if self.emulation {
            0x0100 | (value & 0xFF)
        } else {
            value
        };
    }

    /// An implied instruction: its one internal cycle, then `operation`.
    fn implied(&mut self, operation: impl FnOnce(&mut Self)) {
        self.idle();
        operation(self);
    }

    /// A read-modify-write, MLB low through it: the operand read; a cycle
    /// as it's changed, in emulation mode the operand written back as it
    /// was (note 17), else an internal one at the last byte read; the
    /// result, `operation`'s of the value and its width, written, its high
    /// byte first. Or A's, an implied instruction's.
    fn modify(&mut self, mode: Mode, operation: impl FnOnce(&mut Self, u16, bool) -> u16) {
        let wide = !self.status.memory_8bit;
        if let Mode::Accumulator = mode {
            self.idle();
            let result = operation(self, self.a, wide);
            self.a = if wide {
                result
            } else {
                (self.a & 0xFF00) | result
            };
            return;
        }
        let at = self.operand(mode, Access::Modify);
        let lo = self.read(at.addr, VDA | ML);
        let high_at = at.next();
        let value = if wide {
            (self.read(high_at, VDA | ML) as u16) << 8 | lo as u16
        } else {
            lo as u16
        };
        if self.emulation {
            self.write(at.addr, lo, ML);
        } else {
            self.read(if wide { high_at } else { at.addr }, ML);
        }
        let result = operation(self, value, wide);
        if wide {
            self.write(high_at, (result >> 8) as u8, VDA | ML);
        }
        self.write(at.addr, result as u8, VDA | ML);
    }
}

/// A value's mask and its top bit, as wide as `wide` has it: 16 bits or 8.
fn widths(wide: bool) -> (u16, u16) {
    if wide { (0xFFFF, 0x8000) } else { (0xFF, 0x80) }
}
