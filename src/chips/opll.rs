//! Yamaha's OPLL, as ymfm (Aaron Giles', BSD-3) has it, and as Konami's
//! VRC7 has it: 6 channels of 2 operators, a modulator and a carrier, the
//! modulator's output (the sample before's) its carrier's phase moved by,
//! its own two before fed back on it; their envelopes 7 bits, as the
//! chip's are; an LFO of AM and one of PM, both fixed. No rhythm: the VRC7
//! has none.
//!
//! An instrument's 8 bytes say each operator's AM, PM (vibrato), envelope
//! type (sustained, or percussive), key scaling of rate and of level, its
//! multiple, its attack, decay, sustain level and release rate; the
//! modulator's total level and the channel's feedback; whether each one's
//! sine is half rectified. A channel plays one of the 15 the chip has
//! built in, or the one its registers 0 to 7 set, at its volume ($30 to
//! $35's low 4 bits, the carrier's total level), at a 9-bit F-number and
//! a block ($10 to $15, and $20 to $25's bits 0 to 3), its key on (bit
//! 4), its sustain (bit 5). The VRC7's built in instruments are the
//! nesdev wiki's, dumped from the chip itself; its other registers don't
//! exist, and a write to one does nothing.
//!
//! An operator's phase steps by its F-number, its block and its multiple,
//! the PM LFO added to its F-number; its output's a sine, or half of one,
//! looked up as a log attenuation, the envelope's added, made linear. A
//! key on first depresses its envelope, quickly, to near silence, then
//! attacks; it decays to its sustain level, sustains (or, percussive,
//! goes on down at its release rate), and releases at its release rate,
//! or held (its sustain on) slowly; a carrier releases at key off, a
//! modulator only at the next key on. Total level, key scaling and the AM
//! LFO add to it. A key goes on or off, and a register written takes
//! effect, at the next sample.
//!
//! A sample's 72 of its clocks (49,716 Hz at 3.58 MHz). Its 9-bit DAC,
//! each channel's sample in turn, is taken as their average, as ymfm has
//! it. Held in reset, its registers are 0 and its operators released; its
//! LFOs run on.
//!
//! Left out: its test register, $0F.

use super::fm::{bits, effective_rate, increment, sine};
use serde::{Deserialize, Serialize};

/// Its channels, and their operators, a modulator and a carrier each.
const CHANNELS: usize = 6;
const OPERATORS: usize = CHANNELS * 2;

/// The envelope's states.
const DEPRESS: usize = 0;
const ATTACK: usize = 1;
const DECAY: usize = 2;
const SUSTAIN: usize = 3;
const RELEASE: usize = 4;

/// The envelope's 7 bits, kept as the other chips' 10 are, shifted up 2:
/// its most attenuated (47.6 dB), and an attenuation past which it's
/// silent.
const MAX: u16 = 0x7F << 2;
const QUIET: u16 = MAX - 1;

/// An attack rate at which a key on goes straight to no attenuation.
const ATTACK_FULL: u32 = 60;

/// The depress rate, and the release rates of a percussive instrument
/// and of one held, the data sheet's as ymfm has them.
const DEPRESS_RATE: u32 = 12;
const RELEASE_RATE: u32 = 7;
const HELD_RATE: u32 = 5;

/// The VRC7's 15 built in instruments, bytes 0 to 7: the nesdev wiki's
/// "VRC7 audio", dumped from the chip in a debug mode (siliconpr0n's "VRC7
/// Instrument ROM Dump").
#[rustfmt::skip]
const VRC7_INSTRUMENTS: [[u8; 8]; 15] = [
    [0x03, 0x21, 0x05, 0x06, 0xE8, 0x81, 0x42, 0x27], // Buzzy Bell
    [0x13, 0x41, 0x14, 0x0D, 0xD8, 0xF6, 0x23, 0x12], // Guitar
    [0x11, 0x11, 0x08, 0x08, 0xFA, 0xB2, 0x20, 0x12], // Wurly
    [0x31, 0x61, 0x0C, 0x07, 0xA8, 0x64, 0x61, 0x27], // Flute
    [0x32, 0x21, 0x1E, 0x06, 0xE1, 0x76, 0x01, 0x28], // Clarinet
    [0x02, 0x01, 0x06, 0x00, 0xA3, 0xE2, 0xF4, 0xF4], // Synth
    [0x21, 0x61, 0x1D, 0x07, 0x82, 0x81, 0x11, 0x07], // Trumpet
    [0x23, 0x21, 0x22, 0x17, 0xA2, 0x72, 0x01, 0x17], // Organ
    [0x35, 0x11, 0x25, 0x00, 0x40, 0x73, 0x72, 0x01], // Bells
    [0xB5, 0x01, 0x0F, 0x0F, 0xA8, 0xA5, 0x51, 0x02], // Vibes
    [0x17, 0xC1, 0x24, 0x07, 0xF8, 0xF8, 0x22, 0x12], // Vibraphone
    [0x71, 0x23, 0x11, 0x06, 0x65, 0x74, 0x18, 0x16], // Tutti
    [0x01, 0x02, 0xD3, 0x05, 0xC9, 0x95, 0x03, 0x02], // Fretless
    [0x61, 0x63, 0x0C, 0x00, 0x94, 0xC0, 0x33, 0xF6], // Synth Bass
    [0x21, 0x72, 0x0D, 0x00, 0xC1, 0xD5, 0x56, 0x06], // Sweep
];

/// The attenuation key scaling adds at block 7, by the F-number's top 4
/// bits, in 0.75 dB; 8 less each block below.
const KEY_SCALE: [i32; 16] = [
    0, 24, 32, 37, 40, 43, 45, 47, 48, 50, 51, 52, 53, 54, 55, 56,
];

/// The PM LFO's steps, in eighths of the F-number's top 3 bits.
const PM_SCALE: [i32; 8] = [8, 4, 0, -4, -8, -4, 0, 4];

/// What an operator's made of its instrument and its channel, as they're
/// set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Cache {
    /// Its sine, half rectified; whether it takes the AM LFO, and PM.
    rectified: bool,
    am: bool,
    pm: bool,
    /// Its phase step; none with the PM LFO on it, worked out each step.
    phase_step: Option<u32>,
    block_freq: u32,
    /// Its multiple, in halves (0 a half).
    multiple: u32,
    total_level: u32,
    sustain: u32,
    rates: [u32; 5],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Operator {
    /// Its phase, 10.10.
    phase: u32,
    /// Its envelope's attenuation, and its state.
    attenuation: u16,
    state: usize,
    key: bool,
    /// Its key as last written, taken at the next sample.
    keyon: bool,
    cache: Cache,
}

impl Operator {
    fn new() -> Operator {
        Operator {
            phase: 0,
            attenuation: MAX,
            state: RELEASE,
            key: false,
            keyon: false,
            cache: Cache::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Channel {
    /// The modulator's last two outputs, and its newest.
    feedback: [i16; 2],
    feedback_in: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opll {
    regs: Vec<u8>,
    address: u8,
    instruments: [[u8; 8]; 15],
    channels: [Channel; CHANNELS],
    operators: [Operator; OPERATORS],
    env_counter: u32,
    /// Its registers written since it last looked, and its samples since;
    /// its channels sounding.
    modified: bool,
    prepare_count: u32,
    active: u8,
    lfo_am_counter: u16,
    lfo_pm_counter: u16,
    lfo_am: u32,
    /// Its last sample.
    output: i32,
}

impl Opll {
    /// The VRC7's, as it's reset.
    pub fn vrc7() -> Opll {
        Opll {
            regs: vec![0; 0x40],
            address: 0,
            instruments: VRC7_INSTRUMENTS,
            channels: [Channel::default(); CHANNELS],
            operators: [Operator::new(); OPERATORS],
            env_counter: 0,
            modified: true,
            prepare_count: 0,
            active: (1 << CHANNELS) - 1,
            lfo_am_counter: 0,
            lfo_pm_counter: 0,
            lfo_am: 0,
            output: 0,
        }
    }

    /// Held in reset: its registers 0, its operators released and their
    /// phases 0, its feedback gone; its LFOs and envelope counter as they
    /// were.
    pub fn reset(&mut self) {
        self.regs.fill(0);
        self.channels = [Channel::default(); CHANNELS];
        self.operators = [Operator::new(); OPERATORS];
        self.modified = true;
    }

    /// Its last sample.
    pub fn output(&self) -> i32 {
        self.output
    }

    pub fn write_address(&mut self, address: u8) {
        self.address = address;
    }

    /// `data` written to the register at its address, if it has one there:
    /// its own instrument's, $00 to $07; a channel's, $10 to $15, $20 to
    /// $25 (its key's, too) and $30 to $35.
    pub fn write_data(&mut self, data: u8) {
        let index = self.address as usize;
        let exists = match index {
            0x00..=0x07 => true,
            0x10..=0x35 => index & 0x0F < CHANNELS,
            _ => false,
        };
        if !exists {
            return;
        }
        self.regs[index] = data;
        self.modified = true;
        if index & 0xF0 == 0x20 {
            let channel = index & 0x0F;
            for op in [channel * 2, channel * 2 + 1] {
                self.operators[op].keyon = data & 0x10 != 0;
            }
        }
    }

    fn reg(&self, index: usize) -> u32 {
        self.regs[index] as u32
    }

    /// A channel's instrument: its own, 0, or one built in.
    fn instrument(&self, channel: usize) -> [u8; 8] {
        match self.reg(0x30 + channel) >> 4 {
            0 => self.regs[..8].try_into().unwrap(),
            n => self.instruments[n as usize - 1],
        }
    }

    /// Byte `offset` of an operator's instrument, the carrier's the byte
    /// after the modulator's.
    fn op_byte(&self, op: usize, offset: usize) -> u32 {
        self.instrument(op >> 1)[offset + (op & 1)] as u32
    }

    /// A sample: everything stepped, and the channels summed.
    pub fn sample(&mut self) {
        let due = self.prepare_count >= 4096;
        if self.modified || due {
            self.active = 0;
            for channel in 0..CHANNELS {
                if self.prepare(channel) {
                    self.active |= 1 << channel;
                }
            }
            (self.modified, self.prepare_count) = (false, 0);
        } else {
            self.prepare_count += 1;
        }
        self.env_counter = self.env_counter.wrapping_add(4);
        let pm = self.lfos();
        for channel in 0..CHANNELS {
            let ch = &mut self.channels[channel];
            ch.feedback = [ch.feedback[1], ch.feedback_in];
            for op in [channel * 2, channel * 2 + 1] {
                self.envelope(op, self.env_counter >> 2);
                let operator = &mut self.operators[op];
                if operator.state == DEPRESS && operator.attenuation >= 0x1F0 {
                    Self::start_attack(operator);
                }
                let step = match operator.cache.phase_step {
                    Some(step) => step,
                    None => Self::phase_step(&operator.cache, pm),
                };
                let phase = &mut self.operators[op].phase;
                *phase = phase.wrapping_add(step);
            }
        }
        let mut out = 0;
        for channel in 0..CHANNELS {
            if self.active >> channel & 1 != 0 {
                out += self.output_channel(channel);
            }
        }
        self.output = out * 128 / 9;
    }

    /// A channel's operators made of its registers, and their keys taken
    /// as they're held: whether any's sounding.
    fn prepare(&mut self, channel: usize) -> bool {
        let mut sounding = false;
        for op in [channel * 2, channel * 2 + 1] {
            self.operators[op].cache = self.cache(channel, op);
            let key = self.operators[op].keyon;
            let operator = &mut self.operators[op];
            if key != operator.key {
                operator.key = key;
                if !key {
                    if operator.state < RELEASE {
                        operator.state = RELEASE;
                    }
                } else if operator.attenuation < 0x1F0 {
                    operator.state = DEPRESS;
                } else {
                    Self::start_attack(operator);
                }
            }
            sounding |= operator.state != RELEASE || operator.attenuation < QUIET;
        }
        sounding
    }

    /// An attack started, its phase 0: at the full rate, at once.
    fn start_attack(operator: &mut Operator) {
        if operator.state == ATTACK {
            return;
        }
        operator.state = ATTACK;
        operator.phase = 0;
        if operator.cache.rates[ATTACK] >= ATTACK_FULL {
            operator.attenuation = 0;
        }
    }

    fn cache(&self, channel: usize, op: usize) -> Cache {
        let carrier = op & 1 != 0;
        let block_freq = (self.reg(0x20 + channel) & 0x0F) << 8 | self.reg(0x10 + channel);
        let keycode = bits(block_freq, 8, 4);
        let multiple = self.op_byte(op, 0) & 0x0F;
        // 0 to 15 as 0, 1, 2, ... 10, 10, 12, 12, 15, 15, in halves.
        let multiple = ((multiple & 0x0E) | bits(0xC2AA, multiple, 1)) * 2;
        // The modulator's total level its instrument's; the carrier's the
        // channel's volume.
        let mut total_level = if carrier {
            (self.reg(0x30 + channel) & 0x0F) * 4
        } else {
            self.op_byte(op, 2) & 0x3F
        } << 3;
        let ksl = self.op_byte(op, 2) >> 6;
        if ksl != 0 {
            let block = bits(block_freq, 9, 3) as i32;
            let attenuation = KEY_SCALE[bits(block_freq, 5, 4) as usize] - 8 * (block ^ 7);
            total_level += (attenuation.max(0) as u32) << ksl;
        }
        let scaling = keycode >> (2 * ((bits(self.op_byte(op, 0), 4, 1)) ^ 1));
        let rate = |raw: u32| effective_rate(raw * 4, scaling);
        let (ar_dr, sl_rr) = (self.op_byte(op, 4), self.op_byte(op, 6));
        let release_rate = sl_rr & 0x0F;
        let held = self.reg(0x20 + channel) & 0x20 != 0;
        // Sustained, it holds at its sustain level, released at its release
        // rate; percussive, it goes on down at its release rate, released
        // at the data sheet's. Held, it releases slowly either way.
        let (sustain_rate, mut release) = if self.op_byte(op, 0) & 0x20 != 0 {
            (0, if held { HELD_RATE } else { release_rate })
        } else {
            (release_rate, if held { HELD_RATE } else { RELEASE_RATE })
        };
        if !carrier {
            release = 0;
        }
        let mut cache = Cache {
            rectified: self.instrument(channel)[3] >> (3 + (op & 1)) & 1 != 0,
            am: self.op_byte(op, 0) & 0x80 != 0,
            pm: self.op_byte(op, 0) & 0x40 != 0,
            phase_step: None,
            block_freq,
            multiple: multiple.max(1),
            total_level,
            sustain: sl_rr >> 4,
            rates: [
                rate(DEPRESS_RATE),
                rate(ar_dr >> 4),
                rate(ar_dr & 0x0F),
                rate(sustain_rate),
                rate(release),
            ],
        };
        if !cache.pm {
            cache.phase_step = Some(Self::phase_step(&cache, 0));
        }
        cache
    }

    /// An operator's phase step: its F-number, the PM LFO's added if it
    /// takes it, by its block, by its multiple.
    fn phase_step(cache: &Cache, pm: i32) -> u32 {
        let pm = if cache.pm { pm } else { 0 };
        let block_freq = cache.block_freq << 1;
        let fnum = (bits(block_freq, 0, 10) << 2)
            .wrapping_add(((pm * bits(block_freq, 7, 3) as i32) >> 1) as u32)
            & 0xFFF;
        let step = (fnum << bits(block_freq, 10, 3)) >> 2;
        step.wrapping_mul(cache.multiple) >> 1
    }

    /// An operator's envelope stepped, `counter` its count of steps: 7
    /// bits of it, cut off near 48 dB.
    fn envelope(&mut self, op: usize, counter: u32) {
        let operator = &mut self.operators[op];
        if operator.attenuation >= 0x7C << 2 && operator.state != ATTACK {
            operator.attenuation = MAX;
        }
        let mut level = operator.attenuation >> 2;
        if operator.state == ATTACK && level == 0 {
            operator.state = DECAY;
        }
        // Decay ends only within the sustain level's band of 8 steps.
        if operator.state == DECAY && (level >> 3) as u32 == operator.cache.sustain {
            operator.state = SUSTAIN;
        }
        let mut rate = operator.cache.rates[operator.state];
        // A step of 7 bits is 4 of 10: below 48 it counts a quarter as
        // often, above it the rate's 8 less, but for attack, which below
        // 48 steps four times in a burst.
        let fraction_bits = if rate < 48 { 13 } else { 11 };
        if rate >= 48 && operator.state != ATTACK {
            rate -= 8;
        }
        let burst = if operator.state == ATTACK && rate < 48 {
            4
        } else {
            1
        };
        let shift = rate >> 2;
        let counter = counter << shift;
        if bits(counter, 0, fraction_bits) >= burst << shift {
            return;
        }
        let step = increment(rate, bits(counter, shift.max(fraction_bits), 3));
        if operator.state == ATTACK {
            // Rates 60 to 63 jump at key on, and don't step after.
            if rate < ATTACK_FULL {
                let change = ((!level as i16 as i32) * step as i32) >> 4;
                level = (level as i32 + change) as u16;
            }
        } else {
            level = (level + step as u16).min(0x7F);
        }
        operator.attenuation = level << 2;
    }

    /// The LFOs stepped: AM's kept, a triangle of 210 x 64 steps; PM's, of
    /// 8192, returned.
    fn lfos(&mut self) -> i32 {
        let am = self.lfo_am_counter as u32;
        self.lfo_am_counter += 1;
        if am >= 210 * 64 - 1 {
            self.lfo_am_counter = 0;
        }
        self.lfo_am = if am < 105 * 64 {
            am
        } else {
            210 * 64 + 63 - am
        } >> 7;
        let pm = self.lfo_pm_counter;
        self.lfo_pm_counter = pm.wrapping_add(1);
        PM_SCALE[bits(pm as u32, 10, 3) as usize]
    }

    /// An operator's output, 14 bits signed, at a phase.
    fn operator_output(&self, op: usize, phase: u32) -> i32 {
        let operator = &self.operators[op];
        if operator.attenuation > QUIET {
            return 0;
        }
        let phase = phase & 0x3FF;
        let sine = if operator.cache.rectified && phase & 0x200 != 0 {
            sine(0)
        } else {
            sine(phase)
        };
        let mut attenuation = operator.attenuation as u32;
        if operator.cache.am {
            attenuation += self.lfo_am;
        }
        let envelope = (attenuation + operator.cache.total_level).min(MAX as u32) << 2;
        let level = super::fm::volume((sine & 0x7FFF) + envelope) as i32;
        if sine & 0x8000 != 0 { -level } else { level }
    }

    /// A channel's sample: its modulator, fed back on itself, its output
    /// of the sample before moving its carrier's phase; 9 bits of it.
    fn output_channel(&mut self, channel: usize) -> i32 {
        let (modulator, carrier) = (channel * 2, channel * 2 + 1);
        let feedback = self.instrument(channel)[3] as u32 & 7;
        let ch = self.channels[channel];
        let modulation = if feedback != 0 {
            (ch.feedback[0] as i32 + ch.feedback[1] as i32) >> (10 - feedback)
        } else {
            0
        };
        let phase = |op: usize| self.operators[op].phase >> 10;
        let one = self.operator_output(modulator, phase(modulator).wrapping_add(modulation as u32));
        self.channels[channel].feedback_in = one as i16;
        let by = (ch.feedback[1] >> 1) as i32;
        self.operator_output(carrier, phase(carrier).wrapping_add(by as u32)) >> 5
    }
}
