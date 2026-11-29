use crate::cpu::bus::Bus;
use crate::cpu::bus::Signals;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    /// JMP a, (a) and (a,x): in the program's bank.
    pub(crate) fn jmp(&mut self, mode: Mode) {
        match mode {
            Mode::Absolute => self.pc = self.fetch_word(),
            Mode::AbsoluteIndirect => {
                let at = self.fetch_word();
                let lo = self.read(at as u32, Signals::VDA) as u16;
                let hi = self.read(at.wrapping_add(1) as u32, Signals::VDA) as u16;
                self.pc = hi << 8 | lo;
            }
            Mode::AbsoluteIndexedIndirect => {
                let base = self.fetch_word();
                self.io_last();
                self.pc = self.program_pointer(base.wrapping_add(self.x));
            }
            _ => unreachable!("JMP {mode:?}"),
        }
    }

    /// JML al and [a]: to any bank.
    pub(crate) fn jml(&mut self, mode: Mode) {
        match mode {
            Mode::AbsoluteLong => {
                let target = self.fetch_word();
                self.pbr = self.fetch_byte();
                self.pc = target;
            }
            Mode::AbsoluteIndirectLong => {
                let at = self.fetch_word();
                let lo = self.read(at as u32, Signals::VDA) as u16;
                let hi = self.read(at.wrapping_add(1) as u32, Signals::VDA) as u16;
                self.pbr = self.read(at.wrapping_add(2) as u32, Signals::VDA);
                self.pc = hi << 8 | lo;
            }
            _ => unreachable!("JML {mode:?}"),
        }
    }

    /// JMP (a,x) and JSR (a,x)'s pointer, in the program's bank, read as
    /// the program is, with VPA.
    pub(crate) fn program_pointer(&mut self, at: u16) -> u16 {
        let bank = (self.pbr as u32) << 16;
        let lo = self.read(bank | at as u32, Signals::VPA) as u16;
        let hi = self.read(bank | at.wrapping_add(1) as u32, Signals::VPA) as u16;
        hi << 8 | lo
    }
}
