use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn pla(&mut self) {
        self.idle();
        self.idle();
        let lo = self.pop_byte() as u16;
        let value = if self.status.memory_8bit {
            lo
        } else {
            (self.pop_byte() as u16) << 8 | lo
        };
        self.set_a(value);
    }
}
