use crate::cpu::bus::Bus;
use crate::cpu::bus::Signals;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    /// BRK or COP: the signature byte after it fetched, then the interrupt,
    /// the address after the signature pushed.
    pub(crate) fn software_interrupt(&mut self, vectors: (u16, u16)) {
        self.fetch_byte();
        self.interrupt(vectors, true);
    }

    /// IRQ, NMI or ABORT, between instructions: the next instruction's
    /// opcode fetched and thrown away, an internal cycle, then the
    /// interrupt, the address of the next instruction pushed.
    pub(crate) fn hardware_interrupt(&mut self, vectors: (u16, u16)) {
        let at = self.pbr_pc();
        self.read(at, Signals::VDA | Signals::VPA);
        self.io(at);
        self.interrupt(vectors, false);
    }

    /// PBR pushed (not in emulation mode), then PC and P, P's B (X's bit)
    /// 0 in emulation mode for a hardware interrupt; I set and D clear, PBR
    /// 0, the vector.
    fn interrupt(&mut self, (native, emulation): (u16, u16), software: bool) {
        if !self.emulation {
            self.push_byte(self.pbr);
        }
        self.push_byte((self.pc >> 8) as u8);
        self.push_byte(self.pc as u8);
        let mut pushed = self.status;
        if self.emulation && !software {
            pushed.index_8bit = false;
        }
        self.push_byte(pushed.to_byte());
        self.status.interrupt_disable = true;
        self.status.decimal_mode = false;
        self.pbr = 0;
        self.pc = self.vector(if self.emulation { emulation } else { native });
    }
}
