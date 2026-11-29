use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    /// WAI: wait for an interrupt.
    pub(crate) fn wai(&mut self) {
        self.idle();
        self.idle();
        self.waiting = true;
    }

    /// STP: stop, until reset.
    pub(crate) fn stp(&mut self) {
        self.idle();
        self.idle();
        self.stopped = true;
    }
}
