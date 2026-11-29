use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    pub(crate) fn stz(&mut self, mode: Mode) {
        self.store(mode, 0, !self.status.memory_8bit);
    }
}
