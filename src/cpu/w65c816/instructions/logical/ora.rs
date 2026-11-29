use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    pub(crate) fn ora(&mut self, mode: Mode) {
        let value = self.load(mode, !self.status.memory_8bit);
        self.set_a(self.a | value);
    }
}
