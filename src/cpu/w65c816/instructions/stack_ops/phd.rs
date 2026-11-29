use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn phd(&mut self) {
        self.idle();
        self.push_byte_new((self.d >> 8) as u8);
        self.push_byte_new(self.d as u8);
        self.stack_in_page_1();
    }
}
