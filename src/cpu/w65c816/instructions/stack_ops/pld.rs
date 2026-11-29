use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn pld(&mut self) {
        self.idle();
        self.idle();
        let lo = self.pop_byte_new() as u16;
        let hi = self.pop_byte_new() as u16;
        self.stack_in_page_1();
        self.d = hi << 8 | lo;
        self.nz(self.d, true);
    }
}
