use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    /// JSR a and (a,x): the address of its last byte pushed, in the
    /// program's bank.
    pub(crate) fn jsr(&mut self, mode: Mode) {
        match mode {
            Mode::Absolute => {
                let target = self.fetch_word();
                self.io_last();
                let back = self.pc.wrapping_sub(1);
                self.push_byte((back >> 8) as u8);
                self.push_byte(back as u8);
                self.pc = target;
            }
            Mode::AbsoluteIndexedIndirect => {
                let lo = self.fetch_byte() as u16;
                let back = self.pc;
                self.push_byte_new((back >> 8) as u8);
                self.push_byte_new(back as u8);
                let hi = self.fetch_byte() as u16;
                self.io_last();
                self.stack_in_page_1();
                self.pc = self.program_pointer((hi << 8 | lo).wrapping_add(self.x));
            }
            _ => unreachable!("JSR {mode:?}"),
        }
    }

    /// JSL: PBR pushed, then the address of its last byte; to any bank.
    pub(crate) fn jsl(&mut self) {
        let target = self.fetch_word();
        self.push_byte_new(self.pbr);
        self.io(self.sp.wrapping_add(1) as u32);
        let bank = self.fetch_byte();
        let back = self.pc.wrapping_sub(1);
        self.push_byte_new((back >> 8) as u8);
        self.push_byte_new(back as u8);
        self.stack_in_page_1();
        self.pbr = bank;
        self.pc = target;
    }
}
