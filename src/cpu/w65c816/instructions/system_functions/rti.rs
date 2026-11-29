use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    /// RTI: P pulled first, but taken at the end, as note 3 has the status
    /// updated on the last cycle: M and X on the pins till then as they
    /// were. PBR pulled too, but not in emulation mode.
    pub(crate) fn rti(&mut self) {
        self.idle();
        self.idle();
        let p = self.pop_byte();
        let lo = self.pop_byte() as u16;
        let hi = self.pop_byte() as u16;
        self.pc = hi << 8 | lo;
        if !self.emulation {
            self.pbr = self.pop_byte();
        }
        self.set_p(p);
    }
}
