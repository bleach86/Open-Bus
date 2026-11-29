use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn php(&mut self) {
        self.idle();
        self.push_byte(self.status.to_byte());
    }
}
