use crate::cpu::bus::Bus;
use crate::cpu::mos6502::Mos6502;

impl<B: Bus> Mos6502<B> {
    fn ror_set_flags(&mut self, original: u8, result: u8) {
        self.status.carry = (original & 0x01) != 0; // the bit rotated out
        self.status.zero = result == 0;
        self.status.negative = (result & 0x80) != 0;
    }

    /// The byte at `addr` rotated, as the 6502 does it: read, written back
    /// as it was, then written rotated; what it wrote.
    pub(crate) fn ror_memory(&mut self, addr: u16) -> u8 {
        let original = self.read_byte(addr);
        self.modify_cycle(addr, original);
        let carry_in = if self.status.carry { 1 } else { 0 };
        let result = (original >> 1) | (carry_in << 7);
        self.write_byte(addr, result);
        self.ror_set_flags(original, result);
        result
    }

    pub fn ror_accumulator(&mut self) {
        let original = self.a;
        let carry_in = if self.status.carry { 1 } else { 0 };
        self.a = (original >> 1) | (carry_in << 7);
        self.ror_set_flags(original, self.a);

        self.read_byte(self.pc); // the next byte, read and thrown away
    }

    pub fn ror_zero_page(&mut self) {
        let addr = self.fetch_byte() as u16;
        self.ror_memory(addr);
    }

    pub fn ror_zero_page_x(&mut self) {
        let base_addr = self.fetch_byte();
        let addr = base_addr.wrapping_add(self.x) as u16;
        self.read_byte(base_addr as u16); // the base, read before the index is added
        self.ror_memory(addr);
    }

    pub fn ror_absolute(&mut self) {
        let addr = self.fetch_word();
        self.ror_memory(addr);
    }

    pub fn ror_absolute_x(&mut self) {
        let base_addr = self.fetch_word();
        let addr = base_addr.wrapping_add(self.x as u16);
        // The 6502 takes the cycle before the carry, a page crossed or not;
        // a 65C02's shifts, only if one is.
        if self.cmos() {
            self.read_if_page_crossed(base_addr, addr);
        } else {
            self.read_before_carry(base_addr, addr);
        }
        self.ror_memory(addr);
    }
}
