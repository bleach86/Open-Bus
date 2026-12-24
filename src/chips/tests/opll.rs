//! The OPLL, the VRC7's: its sound sample for sample as ymfm's DS1001
//! (given the nesdev wiki's instruments, the VRC7's own), through every
//! built in instrument and its own, feedback, both waves, AM and PM, key
//! scaling of rate and level, attack at once, sustained and percussive,
//! held, released, a key on while it's sounding, an instrument changed
//! as it plays, and reset; and the registers the VRC7 hasn't, written,
//! doing nothing.

#[cfg(test)]
mod tests {
    use crate::chips::opll::Opll;
    use crate::host::zip::crc32;

    /// A register written, and a sample: ('w', register, value); samples:
    /// ('s', how many, 0); reset: ('r', 0, 0).
    #[rustfmt::skip]
    const SCRIPT: &[(char, u16, u8)] = &[
        // Each channel a built in instrument of its own, odd ones, at a
        // volume, F-number and block of its own; some held.
        ('w', 0x30, 0x10), ('w', 0x10, 0x58), ('w', 0x20, 0x13),
        ('w', 0x31, 0x31), ('w', 0x11, 0xAB), ('w', 0x21, 0x15),
        ('w', 0x32, 0x52), ('w', 0x12, 0x20), ('w', 0x22, 0x37),
        ('w', 0x33, 0x73), ('w', 0x13, 0xF0), ('w', 0x23, 0x18),
        ('w', 0x34, 0x94), ('w', 0x14, 0x81), ('w', 0x24, 0x3A),
        ('w', 0x35, 0xB5), ('w', 0x15, 0x6C), ('w', 0x25, 0x1D),
        ('s', 6000, 0),
        // Half released; the others' instruments changed as they play.
        ('w', 0x20, 0x03), ('w', 0x22, 0x27), ('w', 0x24, 0x0A),
        ('w', 0x31, 0xD0), ('w', 0x33, 0xF2), ('w', 0x35, 0xC1),
        ('s', 6000, 0),
        // The even ones, keyed on again while they're released.
        ('w', 0x30, 0x20), ('w', 0x20, 0x14),
        ('w', 0x32, 0x40), ('w', 0x22, 0x16),
        ('w', 0x34, 0x63), ('w', 0x24, 0x1B),
        ('w', 0x31, 0x82), ('w', 0x21, 0x05), ('w', 0x21, 0x12),
        ('w', 0x33, 0xA0), ('w', 0x23, 0x08), ('w', 0x23, 0x19),
        ('w', 0x35, 0xE1), ('w', 0x25, 0x0D), ('w', 0x25, 0x1C),
        ('s', 8000, 0),
        // Its own instrument, everything on: AM, PM, sustained, key
        // scaled rate on the carrier; key scaled level on both, both
        // waves rectified, the most feedback; attack at once.
        ('w', 0x00, 0xE2), ('w', 0x01, 0xD4), ('w', 0x02, 0xC8), ('w', 0x03, 0x9F),
        ('w', 0x04, 0xF2), ('w', 0x05, 0xC3), ('w', 0x06, 0x34), ('w', 0x07, 0x45),
        ('w', 0x30, 0x00), ('w', 0x10, 0xFF), ('w', 0x20, 0x1F),
        ('w', 0x31, 0x03), ('w', 0x11, 0x00), ('w', 0x21, 0x11),
        ('w', 0x32, 0x06), ('w', 0x12, 0x40), ('w', 0x22, 0x18),
        ('s', 20000, 0),
        // It changed as it plays: percussive, its waves whole, less
        // feedback, slower.
        ('w', 0x00, 0x01), ('w', 0x01, 0x01), ('w', 0x03, 0x03),
        ('w', 0x04, 0x54), ('w', 0x05, 0x83), ('w', 0x06, 0xF7), ('w', 0x07, 0x26),
        ('w', 0x30, 0x02), ('w', 0x20, 0x0F), ('w', 0x20, 0x1F),
        ('s', 12000, 0),
        // All released, held and not.
        ('w', 0x20, 0x2F), ('w', 0x21, 0x01), ('w', 0x22, 0x28),
        ('w', 0x23, 0x29), ('w', 0x24, 0x0A), ('w', 0x25, 0x0D),
        ('s', 30000, 0),
        // The rest of the built in instruments, low and high.
        ('w', 0x30, 0x60), ('w', 0x10, 0x30), ('w', 0x20, 0x12),
        ('w', 0x31, 0x80), ('w', 0x11, 0xC0), ('w', 0x21, 0x1E),
        ('w', 0x32, 0xA0), ('w', 0x12, 0x10), ('w', 0x22, 0x10),
        ('w', 0x33, 0xC0), ('w', 0x13, 0x90), ('w', 0x23, 0x17),
        ('w', 0x34, 0xE0), ('w', 0x14, 0x47), ('w', 0x24, 0x1C),
        ('w', 0x35, 0xF0), ('w', 0x15, 0xE5), ('w', 0x25, 0x13),
        ('s', 10000, 0),
        // Reset as they sound, then a note.
        ('r', 0, 0),
        ('s', 200, 0),
        ('w', 0x30, 0x40), ('w', 0x10, 0x80), ('w', 0x20, 0x16),
        ('s', 5000, 0),
    ];

    #[test]
    fn its_sound_is_ymfms_ds1001s_sample_for_sample() {
        let mut opll = Opll::vrc7();
        let mut samples = Vec::new();
        for &(op, a, b) in SCRIPT {
            match op {
                'w' => {
                    opll.write_address(a as u8);
                    opll.write_data(b);
                    opll.sample();
                    samples.push(opll.output());
                }
                's' => {
                    for _ in 0..a {
                        opll.sample();
                        samples.push(opll.output());
                    }
                }
                _ => opll.reset(),
            }
        }
        // ymfm's samples (its ds1001 given the VRC7's instruments, reset,
        // written and generated alike): their count, and the CRC-32 of
        // them as 32-bit numbers.
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(samples.len(), 97_293);
        assert_eq!(crc32(&bytes), 0x2648_7750);
    }

    #[test]
    fn the_registers_the_vrc7_hasnt_do_nothing() {
        let mut opll = Opll::vrc7();
        opll.write_address(0x30);
        opll.write_data(0x10);
        opll.write_address(0x20);
        opll.write_data(0x18);
        opll.sample();
        let before = opll.clone();
        // Rhythm, test, the 7th to 9th channels', and past them.
        for register in [
            0x08, 0x0E, 0x0F, 0x16, 0x18, 0x26, 0x28, 0x36, 0x38, 0x3F, 0x40, 0xFF,
        ] {
            opll.write_address(register);
            opll.write_data(0xFF);
        }
        opll.write_address(0x20);
        assert_eq!(opll, before);
    }
}
