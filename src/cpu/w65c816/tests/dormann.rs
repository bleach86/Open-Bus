//! Klaus Dormann's 6502 functional test and Bruce Clark's decimal test on
//! the 65C816, unmodified, as `cpu/tests/dormann.rs` runs them on the 6502:
//! loaded, reset, PC set to the test's start, run until it's caught in a
//! jump to itself, then where it was caught checked.
//!
//! - The functional test, in emulation mode, as 6502 code runs on an 816:
//!   every documented 6502 instruction, addressing mode and flag, decimal
//!   mode, BRK and RTI (in native mode its BRK and RTI frames would be the
//!   816's, which it doesn't expect). It succeeds at $3469.
//! - The decimal test assembled for the 65816 (cputype 2): every pair of
//!   bytes, valid BCD or not, both carries, the result and N, V, Z and C,
//!   each as Bruce Clark found the 65816 makes them. In emulation mode, and
//!   in native mode with M and X 1, 8 bits as the test is. ERROR ($0B) 0 at
//!   `done` if all were right.
//!
//! `tools/fetch-dormann` puts the tests in target/dormann/; without them
//! these fail.

use crate::cpu::w65c816::{Variant, W65C816};
use crate::cpu::{Cpu, FULL_SPEED};
use crate::machines::basic::Memory;
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("target/dormann")
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(dir().join(name))
        .unwrap_or_else(|_| panic!("target/dormann/{name} missing: run tools/fetch-dormann"))
}

/// Run until caught in a jump or branch to itself, for up to `cycles`.
fn run_to_trap(cpu: &mut W65C816<Memory>, cycles: u32) {
    while cpu.clock < cycles {
        cpu.execute(100_000);
        let at = cpu.pc;
        cpu.execute(1);
        if cpu.pc == at {
            return;
        }
    }
}

#[test]
fn dormann_functional_test_65816() {
    let image = read("6502_functional_test.bin");
    let mut cpu = W65C816::with_bus(Memory::default(), Variant::W65C816S, FULL_SPEED);
    cpu.memory.data.copy_from_slice(&image);
    cpu.reset();
    cpu.pc = 0x0400;
    run_to_trap(&mut cpu, 200_000_000);
    assert!(
        cpu.pc == 0x3469,
        "trapped at ${:04X} (A ${:04X} X ${:04X} Y ${:04X} S ${:04X} P ${:02X})",
        cpu.pc,
        cpu.a,
        cpu.x,
        cpu.y,
        cpu.sp,
        cpu.status.to_byte()
    );
}

#[test]
fn dormann_decimal_test_65816() {
    let program = read("65816_decimal_test.bin");
    let labels = std::fs::read_to_string(dir().join("65816_decimal_test.lbl"))
        .expect("target/dormann/65816_decimal_test.lbl missing: run tools/fetch-dormann");
    let done = labels
        .lines()
        .find(|line| line.ends_with(" .done"))
        .map(|line| u16::from_str_radix(&line[3..9], 16).unwrap())
        .expect("done in the labels");
    for native in [false, true] {
        let mut cpu = W65C816::with_bus(Memory::default(), Variant::W65C816S, FULL_SPEED);
        cpu.memory.data[0x0200..0x0200 + program.len()].copy_from_slice(&program);
        cpu.reset();
        cpu.emulation = !native; // M and X stay 1, from reset
        cpu.pc = 0x0200;
        run_to_trap(&mut cpu, 100_000_000);
        let mode = if native { "native" } else { "emulation" };
        assert_eq!(cpu.pc, done, "{mode} mode: stopped short of done");
        assert_eq!(
            cpu.memory.data[0x0B],
            0,
            "{mode} mode: decimal test failed: {:02X?}",
            &cpu.memory.data[..12]
        );
    }
}
