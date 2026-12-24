//! The controllers: each latched and read a bit at a time from its own
//! register, whichever's held, and the second no different from the first;
//! when a write of $4016 reaches them; and a third and fourth, by a NES's
//! Four Score or a Famicom's expansion port, as nesdev's "Four player
//! adapters" has them.

#[cfg(test)]
mod tests {
    use crate::cpu::bus::Bus;
    use crate::host::display::Gamepad;
    use crate::machines::nes::Nes;
    use crate::machines::nes::cartridge::Cartridge;

    fn nes() -> Nes {
        let mut image = b"NES\x1A\x01\x01".to_vec();
        image.extend([0; 10]);
        image.extend([0xEA; 0x4000 + 0x2000]);
        Nes::new(Cartridge::new(&image).unwrap())
    }

    /// $4016 written, and the time for it to reach the controllers.
    fn write(nes: &mut Nes, value: u8) {
        nes.write(0x4016, value);
        nes.tick();
        nes.tick();
    }

    /// $4016 strobed, then eight reads of `register`, a bit each.
    fn read(nes: &mut Nes, register: u16) -> [u8; 8] {
        write(nes, 1);
        write(nes, 0);
        [0; 8].map(|_| nes.read(register) & 1)
    }

    #[test]
    fn each_controller_is_read_from_its_own_register() {
        let mut nes = nes();
        nes.gamepads[0] = Gamepad {
            a: true,
            select: true,
            up: true,
            ..Gamepad::default()
        };
        nes.gamepads[1] = Gamepad {
            b: true,
            start: true,
            right: true,
            ..Gamepad::default()
        };
        // A, B, Select, Start, Up, Down, Left, Right.
        assert_eq!(read(&mut nes, 0x4016), [1, 0, 1, 0, 1, 0, 0, 0]);
        assert_eq!(read(&mut nes, 0x4017), [0, 1, 0, 1, 0, 0, 0, 1]);
    }

    #[test]
    fn neither_shifts_the_other() {
        let mut nes = nes();
        nes.gamepads[0] = Gamepad {
            a: true,
            ..Gamepad::default()
        };
        nes.gamepads[1] = Gamepad {
            a: true,
            b: true,
            ..Gamepad::default()
        };
        write(&mut nes, 1);
        write(&mut nes, 0);
        assert_eq!(nes.read(0x4016) & 1, 1, "the first's A");
        assert_eq!(nes.read(0x4016) & 1, 0, "the first's B");
        assert_eq!(
            nes.read(0x4017) & 1,
            1,
            "the second's A, after the first's B"
        );
        assert_eq!(nes.read(0x4017) & 1, 1, "the second's B");
    }

    #[test]
    fn the_second_reads_1s_past_its_8_as_the_first_does() {
        let mut nes = nes();
        for register in [0x4016, 0x4017] {
            read(&mut nes, register);
            assert_eq!(nes.read(register) & 1, 1, "${register:04X} past its 8");
        }
    }

    #[test]
    fn the_seconds_d_pads_opposites_cant_both_be_held() {
        let mut nes = nes();
        nes.gamepads[1] = Gamepad {
            up: true,
            down: true,
            left: true,
            right: true,
            ..Gamepad::default()
        };
        assert_eq!(read(&mut nes, 0x4017), [0; 8]);
    }

    #[test]
    fn while_latching_each_reads_its_a() {
        let mut nes = nes();
        nes.gamepads[1] = Gamepad {
            a: true,
            ..Gamepad::default()
        };
        write(&mut nes, 1);
        for _ in 0..4 {
            assert_eq!((nes.read(0x4016) & 1, nes.read(0x4017) & 1), (0, 1));
        }
    }

    /// A 1 written to $4016 for a cycle, as DEC $4016 does, its value's
    /// bit 0 set, starting on a get or not: what's then read of A, held.
    fn strobe_for_a_cycle(on_a_get: bool) -> u8 {
        let mut nes = nes();
        read(&mut nes, 0x4016); // nothing latched but 1s from here
        nes.gamepads[0] = Gamepad {
            a: true,
            ..Gamepad::default()
        };
        if (nes.cycles % 2 == 1) != on_a_get {
            nes.tick();
        }
        nes.write(0x4016, 1);
        nes.tick();
        nes.write(0x4016, 0);
        nes.tick();
        nes.tick();
        nes.read(0x4016) & 1
    }

    #[test]
    fn a_strobe_of_a_cycle_from_a_get_to_a_put_is_seen() {
        assert_eq!(strobe_for_a_cycle(true), 1, "A latched");
    }

    #[test]
    fn a_strobe_of_a_cycle_from_a_put_to_a_get_is_not() {
        let unlatched = {
            let mut nes = nes();
            read(&mut nes, 0x4016);
            nes.read(0x4016) & 1
        };
        assert_eq!(strobe_for_a_cycle(false), unlatched, "the 1s after the 8th");
    }

    /// Players 3 and 4 holding what they do in the tests below: the third
    /// A and Up, the fourth B and Right.
    fn four(nes: &mut Nes) {
        nes.four_players = true;
        nes.gamepads[2] = Gamepad {
            a: true,
            up: true,
            ..Gamepad::default()
        };
        nes.gamepads[3] = Gamepad {
            b: true,
            right: true,
            ..Gamepad::default()
        };
    }

    /// $4016 strobed, then `n` reads of `register`, all its bits.
    fn reads(nes: &mut Nes, register: u16, n: usize) -> Vec<u8> {
        write(nes, 1);
        write(nes, 0);
        (0..n).map(|_| nes.read(register) & 3).collect()
    }

    #[test]
    fn a_four_scores_ports_each_read_24_bits_then_1s() {
        let mut nes = nes();
        four(&mut nes);
        nes.gamepads[0].select = true;
        nes.gamepads[1].start = true;
        // nesdev's tables: the first's 8 (the second's at $4017), then the
        // third's (the fourth's), then 0,0,0,1,0,0,0,0 ($4016) or
        // 0,0,1,0,0,0,0,0 ($4017); then 1s.
        let first = [0, 0, 1, 0, 0, 0, 0, 0];
        let third = [1, 0, 0, 0, 1, 0, 0, 0];
        let signature = [0, 0, 0, 1, 0, 0, 0, 0];
        let ones = [1; 4];
        assert_eq!(
            reads(&mut nes, 0x4016, 28),
            [&first[..], &third, &signature, &ones].concat()
        );
        let second = [0, 0, 0, 1, 0, 0, 0, 0];
        let fourth = [0, 1, 0, 0, 0, 0, 0, 1];
        let signature = [0, 0, 1, 0, 0, 0, 0, 0];
        assert_eq!(
            reads(&mut nes, 0x4017, 28),
            [&second[..], &fourth, &signature, &ones].concat()
        );
    }

    #[test]
    fn a_famicoms_third_and_fourth_are_on_bit_1_each_8_then_1s() {
        let mut nes = nes();
        four(&mut nes);
        nes.as_famicom();
        nes.gamepads[0].a = true;
        // The first's on bit 0, the third's on bit 1, together: A and Up
        // held by the third, A by the first as well.
        assert_eq!(reads(&mut nes, 0x4016, 10), [3, 0, 0, 0, 2, 0, 0, 0, 3, 3]);
        assert_eq!(reads(&mut nes, 0x4017, 10), [0, 2, 0, 0, 0, 0, 0, 2, 3, 3]);
    }

    #[test]
    fn without_them_its_as_ever_8_bits_on_bit_0_then_1s() {
        let mut nes = nes();
        four(&mut nes);
        nes.four_players = false;
        for register in [0x4016, 0x4017] {
            assert_eq!(
                reads(&mut nes, register, 10),
                [0, 0, 0, 0, 0, 0, 0, 0, 1, 1]
            );
        }
    }
}
