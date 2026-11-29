use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn nop(&mut self) {
        self.idle();
    }

    /// WDM: its second byte skipped, not fetched.
    pub(crate) fn wdm(&mut self) {
        self.idle();
        self.pc = self.pc.wrapping_add(1);
    }
}
