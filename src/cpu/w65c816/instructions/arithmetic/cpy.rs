use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;
use crate::cpu::w65c816::addressing::Mode;

impl<B: Bus> W65C816<B> {
    pub(crate) fn cpy(&mut self, mode: Mode) {
        let wide = !self.status.index_8bit;
        let value = self.load(mode, wide);
        self.compare(self.y, value, wide);
    }
}
