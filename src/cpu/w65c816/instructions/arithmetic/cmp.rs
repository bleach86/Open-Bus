use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    pub(crate) fn cmp(&mut self, mode: Mode) {
        let wide = !self.status.memory_8bit;
        let value = self.load(mode, wide);
        self.compare(self.a, value, wide);
    }

    /// C, N and Z from `register` less `value`, as wide as `wide`.
    pub(crate) fn compare(&mut self, register: u16, value: u16, wide: bool) {
        let (register, value) = if wide {
            (register, value)
        } else {
            (register & 0xFF, value & 0xFF)
        };
        self.status.carry = register >= value;
        self.nz(register.wrapping_sub(value), wide);
    }
}
