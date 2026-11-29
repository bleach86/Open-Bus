use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::{BRK, COP};

impl<B: Bus> W65C816<B> {
    pub(crate) fn brk(&mut self) {
        self.software_interrupt(BRK);
    }

    pub(crate) fn cop(&mut self) {
        self.software_interrupt(COP);
    }
}
