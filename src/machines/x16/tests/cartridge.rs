//! A cartridge: its .crt file read as x16emu reads it, its banks' kinds,
//! what's in them, their bytes in order, what's written kept in its RAM and
//! not its ROM; an image of its banks as x16emu's -cartbin has it; its
//! NVRAM kept and put back, in all its NVRAM banks; in the X16's slot, from
//! bank 32, in a save state with its ROM left out; and, with its ROM
//! (roms/x16/), the X16 started from it, as the KERNAL finds "CX16".

#[cfg(test)]
mod tests {
    use crate::cpu::Cpu;
    use crate::cpu::DEFAULT_CLOCK_HZ;
    use crate::cpu::bus::Bus;
    use crate::cpu::mos6502::Mos6502;
    use crate::cpu::mos6502::Variant;
    use crate::host::files;
    use crate::host::machine::{Input, Machine};
    use crate::host::save_state;
    use crate::machines::x16::cartridge::{BANK_SIZE, BANKS, Cartridge, Kind};
    use crate::machines::x16::{self, X16};

    /// A .crt file's header, its banks' kinds as `kinds` has them, from 32;
    /// the rest none.
    fn header(kinds: &[(usize, u8)]) -> Vec<u8> {
        let mut file = b"CX16 CARTRIDGE\r\n01.00           ".to_vec();
        let mut text = |what: &str, len: usize| {
            let mut field = what.as_bytes().to_vec();
            field.resize(len, b' ');
            file.extend(field);
        };
        text("Test cart", 32);
        text("Someone", 32);
        text("(c) 2026", 32);
        text("1.0", 32);
        file.resize(256, 0);
        let mut banks = [0u8; BANKS];
        for &(bank, kind) in kinds {
            banks[bank - 32] = kind;
        }
        file.extend(banks);
        file
    }

    /// A bank of `byte`s.
    fn bank(byte: u8) -> Vec<u8> {
        vec![byte; BANK_SIZE]
    }

    /// One of each kind: ROM at 32, RAM at 33, RAM loaded at 34, NVRAM at
    /// 35, NVRAM loaded at 36, an unknown kind at 37; none at 38.
    fn each_kind() -> Vec<u8> {
        let mut file = header(&[(32, 1), (33, 2), (34, 3), (35, 4), (36, 5), (37, 9)]);
        for byte in [0xA0, 0xA2, 0xA4] {
            file.extend(bank(byte));
        }
        file
    }

    fn x16() -> X16 {
        X16::new(&[0xB0; 0x4000]).unwrap()
    }

    #[test]
    fn a_crt_files_banks_are_its_kinds_its_bytes_in_order_for_those_in_it() {
        let cartridge = Cartridge::from_crt(&each_kind()).unwrap();
        assert_eq!(
            cartridge.kinds()[..7],
            [
                Kind::Rom,
                Kind::Ram,
                Kind::LoadedRam,
                Kind::Nvram,
                Kind::LoadedNvram,
                Kind::None,
                Kind::None
            ]
        );
        assert_eq!(cartridge.description, "Test cart");
        assert_eq!(cartridge.rom_size(), BANK_SIZE);
        let at = |bank: u8, addr: u16| cartridge.read(bank, addr);
        assert_eq!(at(32, 0xC000), 0xA0);
        assert_eq!(at(33, 0xC000), 0x00, "RAM as it's turned on");
        assert_eq!(at(34, 0xFFFF), 0xA2);
        assert_eq!(at(35, 0xC123), 0x00);
        assert_eq!(at(36, 0xE000), 0xA4);
        assert_eq!(at(37, 0xC000), 0x00, "an unknown kind: none");
        assert_eq!(at(255, 0xC000), 0x00, "none: 0, as x16emu has it");
    }

    #[test]
    fn a_crt_is_the_x16s_its_facts_a_cartridge_and_its_roms_size() {
        use crate::machines::facts::{System, facts_of, system_of};
        let path = std::path::Path::new("Game.CRT");
        assert_eq!(system_of(path, &each_kind()), System::X16);
        let facts = facts_of(path, each_kind());
        assert!(
            facts.ends_with("\tCOMMANDER X16 CARTRIDGE 16K\t0\t0\t\tGame.CRT"),
            "{facts}"
        );
        let broken = facts_of(path, b"CX16".to_vec());
        assert!(
            broken.contains("\tCOMMANDER X16 CARTRIDGE\t0\t0\tnot an X16 cartridge"),
            "{broken}"
        );
    }

    #[test]
    fn its_ram_and_nvram_are_written_its_rom_and_none_not() {
        let mut cartridge = Cartridge::from_crt(&each_kind()).unwrap();
        for bank in 32..=38 {
            cartridge.write(bank, 0xC010, 0x55);
        }
        let read: Vec<u8> = (32..=38).map(|bank| cartridge.read(bank, 0xC010)).collect();
        assert_eq!(read, [0xA0, 0x55, 0x55, 0x55, 0x55, 0x00, 0x00]);
    }

    #[test]
    fn a_crt_file_not_one_of_another_version_or_cut_short_is_said_to_be() {
        let not = Cartridge::from_crt(b"PK\x03\x04").err().unwrap();
        assert!(not.contains("not an X16 cartridge"), "{not}");
        let mut later = each_kind();
        later[16..21].copy_from_slice(b"02.00");
        let later = Cartridge::from_crt(&later).err().unwrap();
        assert!(later.contains("version 02.00"), "{later}");
        let mut short = each_kind();
        short.truncate(short.len() - 1);
        let short = Cartridge::from_crt(&short).err().unwrap();
        assert!(short.contains("cut short at bank 36"), "{short}");
    }

    #[test]
    fn an_image_of_its_banks_is_ram_from_32_with_it_in_and_ram_to_255() {
        let mut image = bank(0x11);
        image.extend([0x22; 10]);
        let mut cartridge = Cartridge::from_image(&image).unwrap();
        assert_eq!(
            cartridge.kinds()[..3],
            [Kind::LoadedRam, Kind::LoadedRam, Kind::Ram]
        );
        assert!(cartridge.kinds().iter().all(|&kind| kind != Kind::None));
        assert_eq!(cartridge.read(32, 0xFFFF), 0x11);
        assert_eq!(cartridge.read(33, 0xC009), 0x22);
        assert_eq!(
            cartridge.read(33, 0xC00A),
            0x00,
            "the rest of its last bank 0s"
        );
        cartridge.write(32, 0xC000, 0x99);
        cartridge.write(255, 0xFFFF, 0x98);
        assert_eq!(
            (cartridge.read(32, 0xC000), cartridge.read(255, 0xFFFF)),
            (0x99, 0x98)
        );
        assert!(Cartridge::from_image(&[]).is_err());
        assert!(Cartridge::from_image(&vec![0; BANKS * BANK_SIZE + 1]).is_err());
    }

    #[test]
    fn a_file_is_a_crt_as_it_starts_or_is_named_else_an_image() {
        assert_eq!(
            Cartridge::from_file(&each_kind(), false).unwrap().kinds()[0],
            Kind::Rom
        );
        assert_eq!(
            Cartridge::from_file(&[1, 2, 3], false).unwrap().kinds()[0],
            Kind::LoadedRam
        );
        assert!(
            Cartridge::from_file(&[1, 2, 3], true).is_err(),
            "a .crt that isn't one"
        );
    }

    #[test]
    fn its_nvram_is_its_nvram_banks_one_after_another_and_put_back_in_all() {
        let mut cartridge = Cartridge::from_crt(&each_kind()).unwrap();
        assert!(cartridge.has_nvram());
        assert!(!cartridge.nvram_written);
        cartridge.write(33, 0xC000, 0x01);
        assert!(!cartridge.nvram_written, "RAM's not kept");
        cartridge.write(35, 0xC000, 0x35);
        assert!(cartridge.nvram_written);
        let kept = cartridge.nvram();
        assert_eq!(kept.len(), 2 * BANK_SIZE);
        assert_eq!((kept[0], kept[1], kept[BANK_SIZE]), (0x35, 0x00, 0xA4));
        let mut again = Cartridge::from_crt(&each_kind()).unwrap();
        let mut saved = bank(0x77);
        saved.extend(bank(0x78));
        again.restore_nvram(&saved);
        assert_eq!(
            (again.read(35, 0xC000), again.read(36, 0xFFFF)),
            (0x77, 0x78),
            "the uninitialized NVRAM's put back too, as a battery keeps it"
        );
        assert_eq!(again.read(34, 0xC000), 0xA2, "not RAM's");
        let none = Cartridge::from_crt(&header(&[(32, 2)])).unwrap();
        assert!(!none.has_nvram());
    }

    #[test]
    fn in_its_slot_its_banks_are_from_32_the_x16s_rom_below() {
        let mut x16 = x16();
        x16.write(0x0001, 32);
        assert_eq!(x16.read(0xC000), 0xC0, "no cartridge: nothing");
        x16.write(0xC000, 0x12);
        x16.insert(Cartridge::from_crt(&each_kind()).unwrap(), None);
        assert_eq!(x16.read(0xC000), 0xA0);
        x16.write(0x0001, 33);
        x16.write(0xD000, 0x12);
        assert_eq!(x16.read(0xD000), 0x12);
        x16.write(0x0001, 31);
        assert_eq!(x16.read(0xC000), 0xFF, "the X16's own, erased");
        x16.write(0x0001, 0);
        x16.write(0xD000, 0x34);
        assert_eq!(x16.read(0xD000), 0xB0, "its ROM not written");
        x16.write(0x0001, 33);
        assert_eq!(x16.read(0xD000), 0x12);
        assert!(x16.identity().ends_with(&format!(
            ", cartridge {:08X}",
            crate::host::zip::crc32(&each_kind())
        )));
    }

    #[test]
    fn its_nvram_is_read_from_its_file_and_saved_there_as_its_written() {
        let file = std::env::temp_dir().join(format!("cpu_emu_{}_cart.srm", std::process::id()));
        let mut saved = bank(0x41);
        saved.extend(bank(0x42));
        std::fs::write(&file, &saved).unwrap();
        let mut x16 = x16();
        x16.insert(Cartridge::from_crt(&each_kind()).unwrap(), Some(&file));
        x16.write(0x0001, 36);
        assert_eq!(x16.read(0xC000), 0x42);
        x16.write(0x0001, 35);
        x16.write(0xC001, 0x99);
        x16.keep_saved(false);
        files::all_saved();
        let kept = std::fs::read(&file).unwrap();
        assert_eq!((kept[0], kept[1], kept[BANK_SIZE]), (0x41, 0x99, 0x42));
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn in_a_save_state_its_ram_is_kept_its_rom_left_out() {
        let mut cpu = Mos6502::with_bus(x16(), Variant::Nmos6502, DEFAULT_CLOCK_HZ);
        let without = save_state::state(&cpu).unwrap().len();
        cpu.memory_mut()
            .insert(Cartridge::from_crt(&each_kind()).unwrap(), None);
        cpu.memory_mut().write(0x0001, 33);
        cpu.memory_mut().write(0xC000, 0x21);
        let state = save_state::state(&cpu).unwrap();
        let more = state.len() - without;
        assert!(
            (4 * BANK_SIZE..5 * BANK_SIZE).contains(&more),
            "its 4 banks of RAM, its ROM left out: {more} bytes more"
        );
        cpu.memory_mut().write(0xC000, 0x22);
        save_state::restore(&mut cpu, &state).unwrap();
        assert_eq!(cpu.memory_mut().read(0xC000), 0x21);
        cpu.memory_mut().write(0x0001, 32);
        assert_eq!(
            cpu.memory_mut().read(0xC000),
            0xA0,
            "its ROM, the running one's"
        );
        let mut other = Mos6502::with_bus(x16(), Variant::Nmos6502, DEFAULT_CLOCK_HZ);
        let not = save_state::restore(&mut other, &state).err().unwrap();
        assert!(not.contains("cartridge"), "{not}");
    }

    #[test]
    fn the_x16_starts_from_a_cartridge_with_cx16_at_c000() {
        let Some(rom) = x16::rom_file() else {
            eprintln!("x16 test: no ROM; put a release's rom.bin in roms/x16/");
            return;
        };
        // "CX16", then: LDA #$42, STA $0400, and round again.
        let mut image = b"CX16".to_vec();
        image.extend([0xA9, 0x42, 0x8D, 0x00, 0x04, 0x4C, 0x09, 0xC0]);
        let cartridge = Cartridge::from_image(&image).unwrap();
        let mut cpu = x16::build(&rom.to_string_lossy(), None, Some((cartridge, None))).unwrap();
        // R49 gets there after 100 frames or so, its hardware set up.
        for _ in 0..150 {
            cpu.memory_mut().input(Input::default());
            cpu.run_frame();
        }
        assert_eq!(cpu.memory_mut().ram[0x0400], 0x42);
        assert_eq!((cpu.memory_mut().ram[1], cpu.pc() & 0xFFFC), (32, 0xC008));
    }
}
