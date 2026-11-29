use crate::cpu::bus::Bus;
use crate::cpu::mos6502::Mos6502;

impl<B: Bus> Mos6502<B> {
    pub fn lda_set_status(&mut self) {
        self.status.zero = self.a == 0;
        self.status.negative = (self.a & 0x80) != 0;
    }

    pub fn lda_immediate(&mut self) {
        let value = self.fetch_byte();
        self.a = value;
        self.lda_set_status();
    }

    pub fn lda_zero_page(&mut self) {
        let addr = self.fetch_byte() as u16;
        let value = self.read_byte(addr);
        self.a = value;

        self.lda_set_status();
    }

    pub fn lda_zero_page_x(&mut self) {
        let base_addr = self.fetch_byte();
        let addr = base_addr.wrapping_add(self.x) as u16;
        self.read_byte(base_addr as u16); // the base, read before the index is added
        let value = self.read_byte(addr);

        self.a = value;

        self.lda_set_status();
    }

    pub fn lda_absolute(&mut self) {
        let addr = self.fetch_word();
        let value = self.read_byte(addr);
        self.a = value;

        self.lda_set_status();
    }

    pub fn lda_absolute_x(&mut self) {
        let base_addr = self.fetch_word();
        let addr = base_addr.wrapping_add(self.x as u16);
        self.read_if_page_crossed(base_addr, addr);
        let value = self.read_byte(addr);

        self.a = value;

        self.lda_set_status();
    }

    pub fn lda_absolute_y(&mut self) {
        let base_addr = self.fetch_word();
        let addr = base_addr.wrapping_add(self.y as u16);
        self.read_if_page_crossed(base_addr, addr);
        let value = self.read_byte(addr);

        self.a = value;

        self.lda_set_status();
    }

    pub fn lda_indirect_x(&mut self) {
        let addr = self.fetch_addr_indirect_x();

        let value = self.read_byte(addr);
        self.a = value;
        self.lda_set_status();
    }

    pub fn lda_indirect_y(&mut self) {
        let addr = self.fetch_addr_indirect_y();

        let value = self.read_byte(addr);
        self.a = value;
        self.lda_set_status();
    }

    pub fn lda_zero_page_indirect(&mut self) {
        let addr = self.fetch_addr_zero_page_indirect();
        let value = self.read_byte(addr);
        self.a = value;
        self.lda_set_status();
    }
}
