use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    /// PER: PC plus its operand pushed.
    pub(crate) fn per(&mut self) {
        let offset = self.fetch_word();
        self.io_last();
        let value = self.pc.wrapping_add(offset);
        self.push_byte_new((value >> 8) as u8);
        self.push_byte_new(value as u8);
        self.stack_in_page_1();
    }
}
