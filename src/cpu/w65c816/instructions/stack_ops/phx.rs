use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn phx(&mut self) {
        self.idle();
        if !self.status.index_8bit {
            self.push_byte((self.x >> 8) as u8);
        }
        self.push_byte(self.x as u8);
    }
}
