use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn tsx(&mut self) {
        self.implied(|cpu| cpu.set_x(cpu.sp));
    }
}
