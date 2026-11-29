use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    /// PEA: its operand pushed.
    pub(crate) fn pea(&mut self) {
        let value = self.fetch_word();
        self.push_byte_new((value >> 8) as u8);
        self.push_byte_new(value as u8);
        self.stack_in_page_1();
    }
}
