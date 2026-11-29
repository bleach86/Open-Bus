use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn rts(&mut self) {
        self.idle();
        self.idle();
        let lo = self.pop_byte() as u16;
        let hi = self.pop_byte() as u16;
        self.io(self.sp as u32);
        self.pc = (hi << 8 | lo).wrapping_add(1);
    }

    /// RTL: back to JSL's bank too.
    pub(crate) fn rtl(&mut self) {
        self.idle();
        self.idle();
        let lo = self.pop_byte_new() as u16;
        let hi = self.pop_byte_new() as u16;
        self.pbr = self.pop_byte_new();
        self.stack_in_page_1();
        self.pc = (hi << 8 | lo).wrapping_add(1);
    }
}
