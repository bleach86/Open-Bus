use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn clc(&mut self) {
        self.implied(|cpu| cpu.status.carry = false);
    }

    pub(crate) fn sec(&mut self) {
        self.implied(|cpu| cpu.status.carry = true);
    }

    pub(crate) fn cli(&mut self) {
        self.implied(|cpu| cpu.status.interrupt_disable = false);
    }

    pub(crate) fn sei(&mut self) {
        self.implied(|cpu| cpu.status.interrupt_disable = true);
    }

    pub(crate) fn cld(&mut self) {
        self.implied(|cpu| cpu.status.decimal_mode = false);
    }

    pub(crate) fn sed(&mut self) {
        self.implied(|cpu| cpu.status.decimal_mode = true);
    }

    pub(crate) fn clv(&mut self) {
        self.implied(|cpu| cpu.status.overflow = false);
    }

    /// REP: P's bits that its operand has set, cleared.
    pub(crate) fn rep(&mut self) {
        let bits = self.fetch_byte();
        self.io_last();
        self.set_p(self.status.to_byte() & !bits);
    }

    /// SEP: P's bits that its operand has set, set.
    pub(crate) fn sep(&mut self) {
        let bits = self.fetch_byte();
        self.io_last();
        self.set_p(self.status.to_byte() | bits);
    }

    /// XCE: C and E swapped. Into emulation mode, M and X 1, X's and Y's
    /// high bytes 0, S in page 1.
    pub(crate) fn xce(&mut self) {
        self.implied(|cpu| {
            std::mem::swap(&mut cpu.status.carry, &mut cpu.emulation);
            if cpu.emulation {
                cpu.status.memory_8bit = true;
                cpu.status.index_8bit = true;
                cpu.x &= 0xFF;
                cpu.y &= 0xFF;
                cpu.sp = 0x0100 | (cpu.sp & 0xFF);
            }
        });
    }
}
