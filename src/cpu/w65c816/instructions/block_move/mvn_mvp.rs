use crate::cpu::bus::Bus;
use crate::cpu::bus::Signals;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn mvn(&mut self) {
        self.block_move(true);
    }

    pub(crate) fn mvp(&mut self) {
        self.block_move(false);
    }

    /// MVN (`next`) or MVP: a byte from the source bank at X to the
    /// destination bank at Y, in 7 cycles, X and Y on or back a byte, A
    /// down one; and the instruction again, from its start, until A goes
    /// past 0. An interrupt can come between its bytes.
    fn block_move(&mut self, next: bool) {
        let destination = self.fetch_byte() as u32;
        let source = self.fetch_byte() as u32;
        self.dbr = destination as u8;
        let value = self.read(source << 16 | self.x as u32, Signals::VDA);
        let to = destination << 16 | self.y as u32;
        self.write(to, value, Signals::VDA);
        self.io(to);
        self.io(to);
        let step = if next { 1 } else { 0xFFFF };
        let mask = if self.status.index_8bit { 0xFF } else { 0xFFFF };
        self.x = self.x.wrapping_add(step) & mask;
        self.y = self.y.wrapping_add(step) & mask;
        self.a = self.a.wrapping_sub(1);
        if self.a != 0xFFFF {
            self.pc = self.pc.wrapping_sub(3);
        }
    }
}
