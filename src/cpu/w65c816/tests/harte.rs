//! Tom Harte's 65C816 tests (SingleStepTests/65816, MIT): for each of the
//! 256 opcodes, in emulation mode and in native mode, 10,000 cases of one
//! instruction each (MVN and MVP 100, each run to the end of its move):
//! the registers and memory before and after, and every bus cycle, its
//! address, its value, and the CPU's pins on it (VDA, VPA, VPB, RWB, E, M,
//! X and MLB). Each case is run on the CPU and all of it compared.
//!
//! Where the tests came from their README doesn't say: unlike the 6502's
//! there's no transistor-level model of the 816 to take them from, so
//! they're a check of the CPU against another's reading of it, a careful
//! one, not against the chip. Where they and WDC's datasheet disagree,
//! that's to be found out, not fitted.
//!
//! The cases' machine puts nothing on the bus on a read with none of VDA,
//! VPA and VPB (their value null, `-` here); those cycles are compared but
//! for their value. A WAI or STP's cycles end with one with no address,
//! the CPU waiting or stopped: that it is, is what's compared there.
//!
//! In emulation mode the cases' starting S can have any high byte, and
//! their final S has $01: as the chip has it (datasheet 7.1), S in page 1
//! whatever was in it; so S is put in page 1 as the case starts, as a real
//! 816 in emulation mode would have it.
//!
//! `tools/fetch-harte-65816` puts the tests (not part of the repository)
//! in target/harte/65816/. They're 2.5 GB, so this test is left out of a
//! plain `cargo test`: `cargo test --release harte_65816 -- --ignored`.
//! Without them it fails.

use crate::cpu::bus::{Bus, Signals};
use crate::cpu::w65c816::{Variant, W65C816};
use crate::cpu::{Cpu, FULL_SPEED};
use std::path::{Path, PathBuf};

struct State {
    pc: u16,
    s: u16,
    a: u16,
    x: u16,
    y: u16,
    p: u8,
    dbr: u8,
    d: u16,
    pbr: u8,
    e: bool,
    ram: Vec<(u32, u8)>,
}

/// A cycle: its address (none, the CPU waiting or stopped), its value (none
/// where the cases' machine put nothing on the bus) and its pins as eight
/// letters.
struct Cycle {
    addr: Option<u32>,
    value: Option<u8>,
    pins: String,
}

struct Case {
    initial: State,
    last: State,
    cycles: Vec<Cycle>,
}

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("target/harte/65816")
}

/// A case's line: see tools/fetch-harte-65816.
fn parse(line: &str) -> Case {
    let sections: Vec<&str> = line.split('|').collect();
    let numbers = |part: &str| -> Vec<u32> {
        part.split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect()
    };
    let state = |regs: &[u32], ram: &[u32]| State {
        pc: regs[0] as u16,
        s: regs[1] as u16,
        a: regs[2] as u16,
        x: regs[3] as u16,
        y: regs[4] as u16,
        p: regs[5] as u8,
        dbr: regs[6] as u8,
        d: regs[7] as u16,
        pbr: regs[8] as u8,
        e: regs[9] != 0,
        ram: ram.chunks(2).map(|pair| (pair[0], pair[1] as u8)).collect(),
    };
    let words: Vec<&str> = sections[4].split_whitespace().collect();
    Case {
        initial: state(&numbers(sections[0]), &numbers(sections[1])),
        last: state(&numbers(sections[2]), &numbers(sections[3])),
        cycles: words
            .chunks(3)
            .map(|cycle| Cycle {
                addr: cycle[0].parse().ok(),
                value: cycle[1].parse().ok(),
                pins: cycle[2].to_string(),
            })
            .collect(),
    }
}

/// 16 MB of RAM, one address space, as the cases have it; every access
/// logged: address, value, whether a write, the pins.
struct TestBus {
    ram: Vec<u8>,
    log: Vec<(u32, u8, bool, Signals)>,
}

impl Bus for TestBus {
    fn read(&mut self, _addr: u16) -> u8 {
        unreachable!("the 65C816 reads with read_long")
    }

    fn write(&mut self, _addr: u16, _value: u8) {
        unreachable!("the 65C816 writes with write_long")
    }

    fn read_long(&mut self, addr: u32, signals: Signals) -> u8 {
        let value = self.ram[addr as usize];
        self.log.push((addr, value, false, signals));
        value
    }

    fn write_long(&mut self, addr: u32, value: u8, signals: Signals) {
        self.ram[addr as usize] = value;
        self.log.push((addr, value, true, signals));
    }
}

/// The pins as the cases write them.
fn pins(write: bool, signals: Signals) -> String {
    let letter = |on: bool, letter: char| if on { letter } else { '-' };
    [
        letter(signals.vda(), 'd'),
        letter(signals.vpa(), 'p'),
        letter(signals.vpb(), 'v'),
        if write { 'w' } else { 'r' },
        letter(signals.0 & Signals::E != 0, 'e'),
        letter(signals.0 & Signals::M != 0, 'm'),
        letter(signals.0 & Signals::X != 0, 'x'),
        letter(signals.ml(), 'l'),
    ]
    .iter()
    .collect()
}

/// The case run on `cpu`: what's wrong, if anything. Its memory is put
/// back to 0 after.
fn check(cpu: &mut W65C816<TestBus>, case: &Case) -> Option<String> {
    let start = &case.initial;
    for &(addr, value) in &start.ram {
        cpu.memory.ram[addr as usize] = value;
    }
    cpu.pc = start.pc;
    cpu.pbr = start.pbr;
    cpu.dbr = start.dbr;
    cpu.a = start.a;
    cpu.x = start.x;
    cpu.y = start.y;
    cpu.d = start.d;
    cpu.emulation = start.e;
    cpu.status.from_byte(start.p);
    cpu.sp = if start.e {
        0x0100 | (start.s & 0xFF)
    } else {
        start.s
    };
    cpu.memory.log.clear();

    // One instruction; MVN and MVP's again until they're done, PC past it.
    let opcode = cpu.memory.ram[((start.pbr as usize) << 16) | start.pc as usize];
    cpu.instruction();
    if matches!(opcode, 0x44 | 0x54) {
        let mut bytes = 1;
        while cpu.pc == start.pc && bytes <= 0x10000 {
            cpu.instruction();
            bytes += 1;
        }
    }

    let last = &case.last;
    let mut wrong = Vec::new();
    let mut compare = |name: &str, got: u32, want: u32| {
        if got != want {
            wrong.push(format!("{name} ${got:X}, not ${want:X}"));
        }
    };
    compare("PC", cpu.pc as u32, last.pc as u32);
    compare("PBR", cpu.pbr as u32, last.pbr as u32);
    compare("DBR", cpu.dbr as u32, last.dbr as u32);
    compare("A", cpu.a as u32, last.a as u32);
    compare("X", cpu.x as u32, last.x as u32);
    compare("Y", cpu.y as u32, last.y as u32);
    compare("S", cpu.sp as u32, last.s as u32);
    compare("D", cpu.d as u32, last.d as u32);
    compare("P", cpu.status.to_byte() as u32, last.p as u32);
    compare("E", cpu.emulation as u32, last.e as u32);
    for &(addr, value) in &last.ram {
        compare(
            &format!("${addr:06X}"),
            cpu.memory.ram[addr as usize] as u32,
            value as u32,
        );
    }

    let accesses: Vec<&Cycle> = case.cycles.iter().filter(|c| c.addr.is_some()).collect();
    let idle = case.cycles.len() - accesses.len();
    if idle > 0 && !(cpu.waiting || cpu.stopped) {
        wrong.push("not waiting or stopped".to_string());
    }
    let log = &cpu.memory.log;
    let shown = |log: &[(u32, u8, bool, Signals)]| {
        log.iter()
            .map(|&(addr, value, write, signals)| {
                format!("{addr:06X} {value:02X} {}", pins(write, signals))
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let want = |cycles: &[&Cycle]| {
        cycles
            .iter()
            .map(|c| {
                let value = c.value.map_or("--".to_string(), |v| format!("{v:02X}"));
                format!("{:06X} {value} {}", c.addr.unwrap(), c.pins)
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let cycles_right = log.len() == accesses.len()
        && log
            .iter()
            .zip(&accesses)
            .all(|(&(addr, value, write, signals), c)| {
                Some(addr) == c.addr
                    && c.value.is_none_or(|v| v == value)
                    && pins(write, signals) == c.pins
            });
    if !cycles_right {
        wrong.push(format!(
            "cycles\n      got  {}\n      want {}",
            shown(log),
            want(&accesses)
        ));
    }

    for &(addr, _, _, _) in log {
        cpu.memory.ram[addr as usize] = 0;
    }
    for &(addr, _) in start.ram.iter().chain(&last.ram) {
        cpu.memory.ram[addr as usize] = 0;
    }
    cpu.waiting = false;
    cpu.stopped = false;

    (!wrong.is_empty()).then(|| wrong.join("; "))
}

/// A file's cases run: how many failed, and the first that did.
fn run_file(path: &Path) -> (usize, usize, Option<String>) {
    let text = std::fs::read_to_string(path).unwrap();
    let mut cpu = W65C816::with_bus(
        TestBus {
            ram: vec![0; 1 << 24],
            log: Vec::new(),
        },
        Variant::W65C816S,
        FULL_SPEED,
    );
    let (mut cases, mut failed, mut first) = (0, 0, None);
    for line in text.lines() {
        let case = parse(line);
        cases += 1;
        if let Some(wrong) = check(&mut cpu, &case) {
            failed += 1;
            first.get_or_insert(wrong);
        }
    }
    (cases, failed, first)
}

#[test]
#[ignore = "2.5 GB of tests: tools/fetch-harte-65816, then --ignored"]
fn harte_65816() {
    let only = std::env::var("HARTE_ONLY").ok();
    let mut names = Vec::new();
    for op in 0..=255u8 {
        for mode in ['e', 'n'] {
            let name = format!("{op:02x}.{mode}");
            if only.as_deref().is_none_or(|only| name.starts_with(only)) {
                names.push(name);
            }
        }
    }
    let missing: Vec<&String> = names
        .iter()
        .filter(|name| !dir().join(format!("{name}.txt")).exists())
        .collect();
    assert!(
        missing.is_empty(),
        "{} of the tests missing ({}...): run tools/fetch-harte-65816",
        missing.len(),
        missing[0]
    );

    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(name) = names.get(at) else { break };
                    let result = run_file(&dir().join(format!("{name}.txt")));
                    results.lock().unwrap().push((name.clone(), result));
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by(|a, b| a.0.cmp(&b.0));

    let mut report = Vec::new();
    let (mut total, mut total_failed) = (0, 0);
    for (name, (cases, failed, first)) in &results {
        total += cases;
        total_failed += failed;
        if *failed > 0 {
            report.push(format!(
                "{name}: {failed} of {cases} failed; first: {}",
                first.as_deref().unwrap_or("")
            ));
        }
    }
    eprintln!(
        "harte_65816: {} files, {total} cases, {total_failed} failed",
        results.len()
    );
    assert!(
        report.is_empty(),
        "{} of {} files failed:\n{}",
        report.len(),
        results.len(),
        report.join("\n")
    );
}
