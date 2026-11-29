use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    pub(crate) fn sbc(&mut self, mode: Mode) {
        let wide = !self.status.memory_8bit;
        let value = self.load(mode, wide);
        self.add(value, wide, true);
    }
}
