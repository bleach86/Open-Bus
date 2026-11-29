use crate::cpu::bus::Bus;
use crate::cpu::bus::Signals;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    /// PEI: the word at D + its operand pushed.
    pub(crate) fn pei(&mut self) {
        let offset = self.direct_offset();
        let at = self.d.wrapping_add(offset);
        let lo = self.read(at as u32, Signals::VDA);
        let hi = self.read(at.wrapping_add(1) as u32, Signals::VDA);
        self.push_byte_new(hi);
        self.push_byte_new(lo);
        self.stack_in_page_1();
    }
}
