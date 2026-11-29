use crate::cpu::bus::Bus;
use crate::cpu::mos6502::Mos6502;

impl<B: Bus> Mos6502<B> {
    pub fn rti(&mut self) {
        self.read_byte(self.pc); // the next byte, read and thrown away
        self.read_byte(self.sp_to_addr()); // the stack, before S moves on
        let status_byte = self.pop_byte();
        self.status.from_byte(status_byte);

        let ret_pc = self.pop_word();
        self.pc = ret_pc;
    }
}
