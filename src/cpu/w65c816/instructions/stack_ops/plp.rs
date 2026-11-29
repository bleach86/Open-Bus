use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn plp(&mut self) {
        self.idle();
        self.idle();
        let p = self.pop_byte();
        self.set_p(p);
    }
}
