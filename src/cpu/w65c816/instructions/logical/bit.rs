use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    /// BIT: Z from A AND the operand; but for BIT #, N and V its top two
    /// bits.
    pub(crate) fn bit(&mut self, mode: Mode) {
        let wide = !self.status.memory_8bit;
        let value = self.load(mode, wide);
        if mode != Mode::Immediate {
            let top = if wide { 0x8000 } else { 0x80 };
            self.status.negative = value & top != 0;
            self.status.overflow = value & (top >> 1) != 0;
        }
        let masked = if wide {
            self.a & value
        } else {
            self.a & value & 0xFF
        };
        self.status.zero = masked == 0;
    }
}
