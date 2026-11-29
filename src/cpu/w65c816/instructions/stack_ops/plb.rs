use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn plb(&mut self) {
        self.idle();
        self.idle();
        self.dbr = self.pop_byte();
        self.nz(self.dbr as u16, false);
    }
}
