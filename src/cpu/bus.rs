/// What the CPU is wired to: everything it reads and writes, one access a
/// cycle, as the 6502 drives its address and data lines and the machine
/// decides what answers. Each machine is a Bus: its RAM, ROM and chips at
/// their addresses.
pub trait Bus {
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, value: u8);

    /// A cycle gone by, as the CPU makes its access on it: for the chips
    /// clocked with the CPU.
    fn tick(&mut self) {}

    /// The RESET line, held by the machine (its Reset key, say): the CPU
    /// does nothing while it is, and resets when it's let go.
    fn reset_held(&self) -> bool {
        false
    }

    /// The IRQ line, held by the machine's devices until they're served:
    /// taken between instructions, unless I is set. As it was at the end
    /// of the cycle before the one just ticked, if the machine is as
    /// exact; as it is, if not.
    fn irq(&self) -> bool {
        false
    }

    /// The NMI line, held by the machine's devices: an NMI taken on its
    /// edge, as it's pulled. As the IRQ line, at the end of the cycle
    /// before.
    fn nmi(&self) -> bool {
        false
    }

    /// VPB, the 65C02's vector pull, low while it reads the vector of an
    /// interrupt, BRK or RESET: `pulling`, as it begins and ends, for a
    /// machine that maps the vectors as it is.
    fn vector_pull(&mut self, _pulling: bool) {}

    /// The RDY line, held by the machine for a DMA of its own: the CPU
    /// halted on its read of `addr`, a cycle at a time, for as long as it
    /// is; the machine's DMA has those cycles, its own work done in their
    /// ticks.
    fn halt(&mut self, _addr: u16) -> bool {
        false
    }

    /// The cycles of the CPU's clock the machine has had besides those
    /// ticked, since it was last asked: a DMA that stops the CPU on any
    /// cycle, a write's too, or an access that stretches its cycle, as the
    /// 7800's MARIA does. Its clock counts them, for the host to keep it to
    /// time.
    fn stolen(&mut self) -> u32 {
        0
    }

    /// Between instructions, as the next is about to be fetched, with
    /// whether I is set: for an emulator's own doing that's safe only
    /// while interrupts are let in, as pasting into a keyboard buffer the
    /// machine's code takes from with them masked.
    fn between_instructions(&mut self, _masked: bool) {}

    /// Whether a frame has ended since it was last asked: the CPU's run
    /// loop handed back then, between instructions, to the host.
    fn hand_back(&mut self) -> bool {
        false
    }

    /// Whether the machine may do what's at `pc` itself, as `trap` does:
    /// asked before every instruction, so it's to be quick.
    fn traps(&self, _pc: u16) -> bool {
        false
    }

    /// The routine at `registers.pc`, about to be run, done by the machine
    /// itself, as an emulator's own in place of the ROM's (x16emu's HostFS
    /// has the KERNAL's calls to a disk): the registers as it leaves them,
    /// and returned from as RTS returns. Whether it did; if not, it's run.
    fn trap(&mut self, _registers: &mut Registers) -> bool {
        false
    }
}

/// The CPU's registers, as a routine the machine does itself has them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Registers {
    pub pc: u16,
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub carry: bool,
    pub zero: bool,
}
