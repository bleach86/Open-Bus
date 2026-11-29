//! The CPU a host runs, whichever it is: the 6502 family's (`CPU`) or the
//! 65C816 (`CPU816`), or a machine's socket that takes either, as the
//! Commander X16's does. What the host needs of it: the machine it's wired
//! to, its clock, a frame run, its registers for the debug panel, and its
//! state, to save and load back.

use crate::cpu::CPU;
use crate::cpu816::CPU816;
use crate::host::machine::Machine;

pub trait Processor {
    type Machine: Machine;

    fn memory(&self) -> &Self::Machine;
    fn memory_mut(&mut self) -> &mut Self::Machine;
    /// Its cycles, as its clock counts them.
    fn clock(&self) -> u32;
    /// Its speed: cycles a second.
    fn clock_hz(&self) -> u32;
    /// A frame, run as fast as it goes, until the machine hands it back.
    fn run_frame(&mut self);
    /// Its registers, a line of the debug panel's.
    fn registers(&self) -> String;

    /// What it is, as a save state's header has it, for a state to be
    /// loaded only into the same: the machine's identity, and the CPU's
    /// where the machine can have another.
    fn identity(&self) -> String {
        self.memory().identity()
    }

    /// Its state: it and its machine, in postcard's encoding of their
    /// serde.
    fn state(&self) -> Result<Vec<u8>, String>;

    /// One as `state` was, the same CPU as this one; its machine still to
    /// have what a state leaves out put back in (`Machine::keep`).
    fn loaded(&self, state: &[u8]) -> Result<Self, String>
    where
        Self: Sized;
}

impl<M: Machine> Processor for CPU<M> {
    type Machine = M;

    fn memory(&self) -> &M {
        &self.memory
    }

    fn memory_mut(&mut self) -> &mut M {
        &mut self.memory
    }

    fn clock(&self) -> u32 {
        self.clock
    }

    fn clock_hz(&self) -> u32 {
        self.clock_hz
    }

    fn run_frame(&mut self) {
        CPU::run_frame(self);
    }

    fn registers(&self) -> String {
        format!(
            "PC {:04X} A{:02X} X{:02X} Y{:02X} S{:02X} P{:02X}",
            self.pc,
            self.a,
            self.x,
            self.y,
            self.sp,
            self.status.to_byte()
        )
    }

    fn state(&self) -> Result<Vec<u8>, String> {
        postcard::to_stdvec(self).map_err(|e| e.to_string())
    }

    fn loaded(&self, state: &[u8]) -> Result<Self, String> {
        postcard::from_bytes(state).map_err(|e| e.to_string())
    }
}

impl<M: Machine> Processor for CPU816<M> {
    type Machine = M;

    fn memory(&self) -> &M {
        &self.memory
    }

    fn memory_mut(&mut self) -> &mut M {
        &mut self.memory
    }

    fn clock(&self) -> u32 {
        self.clock
    }

    fn clock_hz(&self) -> u32 {
        self.clock_hz
    }

    fn run_frame(&mut self) {
        CPU816::run_frame(self);
    }

    fn registers(&self) -> String {
        format!(
            "PC {:02X}:{:04X} A{:04X} X{:04X} Y{:04X} S{:04X} D{:04X} B{:02X} P{:02X}{}",
            self.pbr,
            self.pc,
            self.a,
            self.x,
            self.y,
            self.s,
            self.d,
            self.dbr,
            self.p,
            if self.e { " E" } else { "" }
        )
    }

    fn state(&self) -> Result<Vec<u8>, String> {
        postcard::to_stdvec(self).map_err(|e| e.to_string())
    }

    fn loaded(&self, state: &[u8]) -> Result<Self, String> {
        postcard::from_bytes(state).map_err(|e| e.to_string())
    }
}

/// A machine's CPU socket that takes a 65C02 or a 65C816, as the
/// Commander X16's does: the one fitted. Its state is the CPU's own,
/// without a word of which: a 65C02's is as it would be with no socket,
/// and a state's identity says a 65C816 was fitted (`identity`), so a
/// state's loaded only into the CPU it was saved from.
pub enum Socket<M: Machine> {
    W65C02(CPU<M>),
    W65C816(CPU816<M>),
}

impl<M: Machine> Socket<M> {
    /// The 65C02's machine, with a 65C816 fitted in its place: reset, at
    /// the 65C02's speed.
    pub fn with_65c816(cpu: CPU<M>) -> Self {
        let clock_hz = cpu.clock_hz;
        let mut fitted = CPU816::with_bus(cpu.memory);
        fitted.clock_hz = clock_hz;
        fitted.reset();
        Socket::W65C816(fitted)
    }
}

impl<M: Machine> Processor for Socket<M> {
    type Machine = M;

    fn memory(&self) -> &M {
        match self {
            Socket::W65C02(cpu) => cpu.memory(),
            Socket::W65C816(cpu) => cpu.memory(),
        }
    }

    fn memory_mut(&mut self) -> &mut M {
        match self {
            Socket::W65C02(cpu) => cpu.memory_mut(),
            Socket::W65C816(cpu) => cpu.memory_mut(),
        }
    }

    fn clock(&self) -> u32 {
        match self {
            Socket::W65C02(cpu) => cpu.clock,
            Socket::W65C816(cpu) => cpu.clock,
        }
    }

    fn clock_hz(&self) -> u32 {
        match self {
            Socket::W65C02(cpu) => cpu.clock_hz,
            Socket::W65C816(cpu) => cpu.clock_hz,
        }
    }

    fn run_frame(&mut self) {
        match self {
            Socket::W65C02(cpu) => cpu.run_frame(),
            Socket::W65C816(cpu) => cpu.run_frame(),
        }
    }

    fn registers(&self) -> String {
        match self {
            Socket::W65C02(cpu) => cpu.registers(),
            Socket::W65C816(cpu) => cpu.registers(),
        }
    }

    fn identity(&self) -> String {
        match self {
            Socket::W65C02(cpu) => cpu.memory.identity(),
            Socket::W65C816(cpu) => format!("{}, 65C816", cpu.memory.identity()),
        }
    }

    fn state(&self) -> Result<Vec<u8>, String> {
        match self {
            Socket::W65C02(cpu) => cpu.state(),
            Socket::W65C816(cpu) => cpu.state(),
        }
    }

    fn loaded(&self, state: &[u8]) -> Result<Self, String> {
        Ok(match self {
            Socket::W65C02(cpu) => Socket::W65C02(cpu.loaded(state)?),
            Socket::W65C816(cpu) => Socket::W65C816(cpu.loaded(state)?),
        })
    }
}
