use crate::cpu::bus::Bus;
use crate::cpu::mos6502::{Mos6502, Register};

impl<B: Bus> Mos6502<B> {
    pub fn transfer_register(&mut self, source: Register, destination: Register) {
        let value = match source {
            Register::A => self.a,
            Register::X => self.x,
            Register::Y => self.y,
        };

        match destination {
            Register::A => self.a = value,
            Register::X => self.x = value,
            Register::Y => self.y = value,
        }

        let dest_value = match destination {
            Register::A => self.a,
            Register::X => self.x,
            Register::Y => self.y,
        };

        self.status.zero = dest_value == 0;
        self.status.negative = (dest_value & 0x80) != 0;

        self.read_byte(self.pc); // the next byte, read and thrown away
    }
}
