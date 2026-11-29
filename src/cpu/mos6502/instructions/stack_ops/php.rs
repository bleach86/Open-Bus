use crate::cpu::bus::Bus;
use crate::cpu::mos6502::Mos6502;

impl<B: Bus> Mos6502<B> {
    pub fn php(&mut self) {
        // PHP always pushes with the B flag (bit 4) set.
        let status = self.status.to_byte() | 0x10;

        self.read_byte(self.pc); // the next byte, read and thrown away
        self.push_byte(status);
    }
}
