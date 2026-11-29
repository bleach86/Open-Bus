use crate::cpu::bus::Bus;
use crate::cpu::mos6502::Mos6502;

impl<B: Bus> Mos6502<B> {
    /// The 65C02's PHY.
    pub fn phy(&mut self) {
        self.read_byte(self.pc); // the next byte, read and thrown away
        self.push_byte(self.y);
    }
}
