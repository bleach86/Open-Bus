use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    /// A branch: taken, a cycle more, at its offset; and in emulation mode
    /// another, if it's to another page.
    pub(crate) fn branch(&mut self, taken: bool) {
        let offset = self.fetch_byte() as i8;
        if !taken {
            return;
        }
        let target = self.pc.wrapping_add(offset as u16);
        self.io_last();
        if self.emulation && (target ^ self.pc) & 0xFF00 != 0 {
            self.io_last();
        }
        self.pc = target;
    }

    /// BRL: always, at its 16-bit offset, in its bank.
    pub(crate) fn brl(&mut self) {
        let offset = self.fetch_word();
        self.io_last();
        self.pc = self.pc.wrapping_add(offset);
    }
}
