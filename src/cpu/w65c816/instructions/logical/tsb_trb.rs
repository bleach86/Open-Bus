use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;
use crate::cpu::w65c816::widths;

impl<B: Bus> W65C816<B> {
    /// TSB: A's bits set in the operand; Z from A AND it, as it was.
    pub(crate) fn tsb(&mut self, mode: Mode) {
        self.modify(mode, |cpu, value, wide| {
            let (mask, _) = widths(wide);
            let (value, a) = (value & mask, cpu.a & mask);
            cpu.status.zero = value & a == 0;
            value | a
        });
    }

    /// TRB: A's bits cleared in the operand; Z as TSB's.
    pub(crate) fn trb(&mut self, mode: Mode) {
        self.modify(mode, |cpu, value, wide| {
            let (mask, _) = widths(wide);
            let (value, a) = (value & mask, cpu.a & mask);
            cpu.status.zero = value & a == 0;
            value & !a
        });
    }
}
