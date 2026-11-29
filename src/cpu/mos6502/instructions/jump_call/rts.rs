use crate::cpu::bus::Bus;
use crate::cpu::mos6502::Mos6502;

impl<B: Bus> Mos6502<B> {
    pub fn rts(&mut self) {
        self.read_byte(self.pc); // the next byte, read and thrown away
        self.read_byte(self.sp_to_addr()); // the stack, before S moves on
        let ret_addr = self.pop_word();
        self.read_byte(ret_addr); // the return address, read before it is passed
        self.pc = ret_addr.wrapping_add(1);
    }
}
