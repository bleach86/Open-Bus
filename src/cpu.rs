//! The CPUs: the 6502 family (`mos6502`) and the 65C816 (`w65c816`), each
//! wired to its machine by the bus (`bus`); and what's the same of them all
//! (`Cpu`): how one's built, run, timed and looked at. Each has its own
//! registers and its own variants; a machine that takes either names it by
//! its chip (`Chip`).

pub mod bus;
pub mod mos6502;
pub mod w65c816;

use crate::cpu::bus::Bus;
use crate::host::machine::Machine;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// A CPU's speed when it's not said: 8 MHz.
pub const DEFAULT_CLOCK_HZ: u32 = 8_000_000;
/// A speed to run at as fast as it goes, never kept to time: a test's.
pub const FULL_SPEED: u32 = u32::MAX;
/// How often a run kept to time (`Cpu::execute`) checks it: every 0.5 ms
/// of its time.
const PACES_PER_SECOND: u64 = 2_000;

/// A CPU: wired to its bus, the machine around it; one of its kind's
/// variants; run at its clock's speed.
pub trait Cpu: Sized {
    /// The machine it's wired to.
    type Bus: Bus;
    /// Which of its kind it is.
    type Variant: Copy;
    /// Its registers, all of them, as they are between instructions.
    type Registers: Copy;

    /// One wired to `bus`, `variant`, at `clock_hz`: at power-on, its
    /// RESET still to come (`reset`).
    fn with_bus(bus: Self::Bus, variant: Self::Variant, clock_hz: u32) -> Self;

    /// Reset, as its RESET line has it: its cycles, then the reset vector.
    fn reset(&mut self);

    /// What's next: an instruction and the interrupt after it, if one's
    /// due; or a cycle of waiting, held in reset, or stopped.
    fn step(&mut self);

    /// The machine it's wired to.
    fn memory(&self) -> &Self::Bus;
    fn memory_mut(&mut self) -> &mut Self::Bus;

    fn variant(&self) -> Self::Variant;

    /// Its cycles, as its clock counts them.
    fn clock(&self) -> u32;
    /// Its speed: cycles a second.
    fn clock_hz(&self) -> u32;
    fn set_clock_hz(&mut self, clock_hz: u32);

    /// Where it's running: the address of its next instruction, all of
    /// its address's bits.
    fn pc(&self) -> u32;

    fn registers(&self) -> Self::Registers;
    fn set_registers(&mut self, registers: Self::Registers);

    /// Its registers, a line of the debug panel's.
    fn register_line(&self) -> String;

    /// What it is, as a save state's header has it, for a state to be
    /// loaded only into the same: its machine's identity, and the CPU's
    /// where that's not the 6502 family's.
    fn identity(&self) -> String
    where
        Self::Bus: Machine,
    {
        self.memory().identity()
    }

    /// Run for `cycles` cycles, at least, kept to its clock's time: ahead
    /// of it, it sleeps. An instruction once begun runs all its cycles, so
    /// the last can end past `cycles`.
    fn execute(&mut self, cycles: u32) {
        run_in_time(self, Some(cycles));
    }

    /// Run, kept to time, and never stop.
    fn execute_forever(&mut self) {
        run_in_time(self, None);
    }

    /// A frame: run, as fast as it goes, until the machine hands the run
    /// loop back as the frame ends. Its host keeps it to time.
    fn run_frame(&mut self) {
        while !self.memory_mut().hand_back() {
            self.step();
        }
    }
}

/// `cpu` run for `cycles`, or for ever, kept to its clock: every so often
/// its cycles' time checked against the time gone, and slept off if it's
/// ahead. The time's from the start, so a late wake is made up by the
/// next stretch.
fn run_in_time<C: Cpu>(cpu: &mut C, cycles: Option<u32>) {
    let clock_hz = cpu.clock_hz() as u64;
    let pace_interval = (clock_hz / PACES_PER_SECOND).max(1);
    let mut next_pace = pace_interval;
    let mut total: u64 = 0;
    let start = Instant::now();
    while cycles.is_none_or(|cycles| total < cycles as u64) {
        let before = cpu.clock();
        cpu.step();
        total += cpu.clock().wrapping_sub(before) as u64;
        if total >= next_pace {
            next_pace = total + pace_interval;
            let due =
                Duration::from_nanos((total as u128 * 1_000_000_000 / clock_hz as u128) as u64);
            let gone = start.elapsed();
            if due > gone {
                sleep(due - gone);
            }
        }
    }
}

/// A CPU by its chip, as a machine that takes more than one names it: one
/// of the 6502 family, or a 65C816.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    Mos6502(mos6502::Variant),
    W65C816(w65c816::Variant),
}

impl Chip {
    /// As a command line or a setting names it (`mos6502::Variant::parse`,
    /// `w65c816::Variant::parse`).
    pub fn parse(name: &str) -> Option<Chip> {
        mos6502::Variant::parse(name)
            .map(Chip::Mos6502)
            .or_else(|| w65c816::Variant::parse(name).map(Chip::W65C816))
    }
}
