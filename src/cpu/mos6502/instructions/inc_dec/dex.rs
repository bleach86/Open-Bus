use crate::cpu::bus::Bus;
use crate::cpu::mos6502::Mos6502;

impl<B: Bus> Mos6502<B> {
    pub fn dex(&mut self) {
        self.x = self.x.wrapping_sub(1);
        self.status.zero = self.x == 0;
        self.status.negative = self.x & 0x80 != 0;

        self.read_byte(self.pc); // the next byte, read and thrown away
    }
}
