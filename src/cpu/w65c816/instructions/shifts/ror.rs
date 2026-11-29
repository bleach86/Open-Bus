use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;
use crate::cpu::w65c816::widths;

impl<B: Bus> W65C816<B> {
    pub(crate) fn ror(&mut self, mode: Mode) {
        self.modify(mode, |cpu, value, wide| {
            let (mask, top) = widths(wide);
            let value = value & mask;
            let carry = cpu.status.carry;
            cpu.status.carry = value & 1 != 0;
            let result = (value >> 1) | if carry { top } else { 0 };
            cpu.nz(result, wide);
            result
        });
    }
}
