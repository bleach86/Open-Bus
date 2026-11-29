use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn dey(&mut self) {
        self.implied(|cpu| cpu.set_y(cpu.y.wrapping_sub(1)));
    }
}
