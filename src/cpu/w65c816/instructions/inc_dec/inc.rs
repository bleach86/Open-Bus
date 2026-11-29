use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;
use crate::cpu::w65c816::widths;

impl<B: Bus> W65C816<B> {
    /// Of A, or the operand, as wide as M has it.
    pub(crate) fn inc(&mut self, mode: Mode) {
        self.modify(mode, |cpu, value, wide| {
            let (mask, _) = widths(wide);
            let result = value.wrapping_add(1) & mask;
            cpu.nz(result, wide);
            result
        });
    }
}
