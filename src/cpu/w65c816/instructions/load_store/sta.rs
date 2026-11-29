use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    pub(crate) fn sta(&mut self, mode: Mode) {
        self.store(mode, self.a, !self.status.memory_8bit);
    }
}
