use crate::cpu::bus::Bus;
use crate::cpu::w65c816::W65C816;

impl<B: Bus> W65C816<B> {
    pub(crate) fn tax(&mut self) {
        self.implied(|cpu| cpu.set_x(cpu.a));
    }

    pub(crate) fn tay(&mut self) {
        self.implied(|cpu| cpu.set_y(cpu.a));
    }

    pub(crate) fn txa(&mut self) {
        self.implied(|cpu| cpu.set_a(cpu.x));
    }

    pub(crate) fn tya(&mut self) {
        self.implied(|cpu| cpu.set_a(cpu.y));
    }

    pub(crate) fn txy(&mut self) {
        self.implied(|cpu| cpu.set_y(cpu.x));
    }

    pub(crate) fn tyx(&mut self) {
        self.implied(|cpu| cpu.set_x(cpu.y));
    }

    /// TCD, TDC, TCS and TSC: all 16 bits of C, whatever M is.
    pub(crate) fn tcd(&mut self) {
        self.implied(|cpu| {
            cpu.d = cpu.a;
            cpu.nz(cpu.d, true);
        });
    }

    pub(crate) fn tdc(&mut self) {
        self.implied(|cpu| {
            cpu.a = cpu.d;
            cpu.nz(cpu.a, true);
        });
    }

    pub(crate) fn tcs(&mut self) {
        self.implied(|cpu| cpu.set_sp(cpu.a));
    }

    pub(crate) fn tsc(&mut self) {
        self.implied(|cpu| {
            cpu.a = cpu.sp;
            cpu.nz(cpu.a, true);
        });
    }

    /// XBA: A's two bytes swapped, N and Z from the new low one.
    pub(crate) fn xba(&mut self) {
        self.idle();
        self.idle();
        self.a = self.a.swap_bytes();
        self.nz(self.a, false);
    }
}
