//! Device 8 as a folder, as x16emu's HostFS has it: with the X16's ROM
//! (roms/x16/; without one these tests say so and pass), a program saved
//! into the folder, there on the host, loaded back and run; the directory;
//! folders made and gone into; a program given loaded and run at BASIC's
//! first prompt; and, without a ROM, names matched as FAT matches them, the
//! bus's calls a file's opened, written and read by, and none of another
//! unit's or outside the folder.

#[cfg(test)]
mod tests {
    use crate::cpu::Cpu;
    use crate::cpu::mos6502::Mos6502;
    use crate::host::machine::{Input, Machine};
    use crate::machines::x16::host_fs::{Done, HostFs, Memory};
    use crate::machines::x16::{self, X16};
    use std::path::{Path, PathBuf};

    /// A folder of its own for a test, empty.
    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("cpu_emu_{}_hostfs_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// The X16 with its ROM, device 8 the folder `root`, if there's a ROM.
    fn booting(root: &Path, program: Option<PathBuf>) -> Option<Mos6502<X16>> {
        let Some(rom) = x16::rom_file() else {
            eprintln!("x16 test: no ROM; put a release's rom.bin in roms/x16/");
            return None;
        };
        let mut cpu = x16::build(&rom.to_string_lossy(), None, None).unwrap();
        cpu.memory_mut().share_folder(root, root, program);
        Some(cpu)
    }

    fn frames(cpu: &mut Mos6502<X16>, frames: usize) {
        for _ in 0..frames {
            cpu.memory_mut().input(Input::default());
            cpu.run_frame();
        }
    }

    fn screen(cpu: &Mos6502<X16>) -> String {
        cpu.memory().screen_text().unwrap_or_default()
    }

    #[test]
    fn a_program_saved_is_in_the_folder_and_loads_back_and_runs() {
        let root = folder("save");
        let Some(mut cpu) = booting(&root, None) else {
            return;
        };
        frames(&mut cpu, 200);
        cpu.memory_mut().type_text("10 print 6*7\nsave\"answer\"\n");
        frames(&mut cpu, 60);
        let saved = std::fs::read(root.join("ANSWER")).unwrap();
        assert_eq!(&saved[..2], &[0x01, 0x08], "a program, at $0801");
        cpu.memory_mut().type_text("new\nload\"answer\"\nrun\n");
        frames(&mut cpu, 60);
        let text = screen(&cpu);
        assert!(text.ends_with("RUN\n 42\n\nREADY."), "the screen:\n{text}");
        cpu.memory_mut().type_text("save\"answer\"\n");
        frames(&mut cpu, 60);
        let text = screen(&cpu);
        assert!(text.contains("FILE EXISTS"), "the screen:\n{text}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn its_directory_is_the_folders_and_its_folders_are_gone_into() {
        let root = folder("dir");
        std::fs::write(root.join("game.prg"), vec![1; 1000]).unwrap();
        std::fs::create_dir(root.join("Levels")).unwrap();
        std::fs::write(root.join("Levels/one.dat"), b"one").unwrap();
        let Some(mut cpu) = booting(&root, None) else {
            return;
        };
        frames(&mut cpu, 200);
        cpu.memory_mut().type_text("dos\"$\"\n");
        frames(&mut cpu, 60);
        let text = screen(&cpu);
        assert!(
            text.contains("\"/               \" HOST"),
            "the screen:\n{text}"
        );
        assert!(
            text.contains("4    \"GAME.PRG\"         PRG"),
            "the screen:\n{text}"
        );
        assert!(
            text.contains("0    \"LEVELS\"           DIR"),
            "the screen:\n{text}"
        );
        cpu.memory_mut()
            .type_text("dos\"cd:levels\"\ndos\"md:saves\"\ndos\"$\"\n");
        frames(&mut cpu, 90);
        let text = screen(&cpu);
        assert!(text.contains("\"/LEVELS"), "the screen:\n{text}");
        assert!(text.contains("\"ONE.DAT\""), "the screen:\n{text}");
        assert!(root.join("Levels/SAVES").is_dir(), "made on the host");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_program_given_is_loaded_and_run_at_basics_first_prompt_and_after_a_reset() {
        let root = folder("program");
        // 10 PRINT"HI FROM THE FOLDER"
        let mut program = vec![0x01, 0x08, 0x1A, 0x08, 0x0A, 0x00, 0x99, b'"'];
        program.extend(b"HI FROM THE FOLDER\"\0\0\0");
        std::fs::write(root.join("hi.prg"), &program).unwrap();
        let Some(mut cpu) = booting(&root, Some(root.join("hi.prg"))) else {
            return;
        };
        frames(&mut cpu, 300);
        let text = screen(&cpu);
        assert!(
            text.contains("RUN\nHI FROM THE FOLDER"),
            "the screen:\n{text}"
        );
        cpu.memory_mut().reset_button(true);
        frames(&mut cpu, 2);
        cpu.memory_mut().reset_button(false);
        frames(&mut cpu, 300);
        let text = screen(&cpu);
        assert!(
            text.contains("RUN\nHI FROM THE FOLDER"),
            "after a reset:\n{text}"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Memory for MACPTR, 64K.
    struct Ram(Vec<u8>);

    impl Memory for Ram {
        fn read(&mut self, addr: u16) -> u8 {
            self.0[addr as usize]
        }
        fn write(&mut self, addr: u16, value: u8) {
            self.0[addr as usize] = value;
        }
    }

    /// `name` opened on `channel`, as the KERNAL's OPEN does it.
    fn open(fs: &mut HostFs, channel: u8, name: &[u8]) {
        assert_eq!(fs.listen(0x28), Done::Status(None));
        fs.second(0xF0 | channel);
        for &c in name {
            fs.ciout(c);
        }
        fs.unlisten();
    }

    /// What the command channel says.
    fn status(fs: &mut HostFs) -> String {
        fs.talk(0x48);
        fs.tksa(0x6F);
        let mut said = Vec::new();
        loop {
            let (done, byte) = fs.acptr();
            said.push(byte);
            if done == Done::Status(Some(0x40)) {
                break;
            }
        }
        fs.untalk();
        String::from_utf8_lossy(&said).trim_end().to_string()
    }

    #[test]
    fn a_file_is_written_and_read_back_by_the_buss_calls() {
        let root = folder("bus");
        let mut fs = HostFs::new(&root, &root, None);
        assert_eq!(status(&mut fs), "73,HOST FS V1.0 X16,00,00");
        open(&mut fs, 2, b"Notes.txt,S,W");
        assert_eq!(status(&mut fs), "00, OK,00,00");
        fs.listen(0x28);
        fs.second(0x62);
        for &c in b"hello" {
            assert_eq!(fs.ciout(c), Done::Status(Some(0)));
        }
        fs.unlisten();
        fs.listen(0x28);
        fs.second(0xE2);
        fs.unlisten();
        assert_eq!(std::fs::read(root.join("Notes.txt")).unwrap(), b"hello");
        open(&mut fs, 2, b"NOTES.TXT");
        fs.talk(0x48);
        fs.tksa(0x62);
        let mut ram = Ram(vec![0; 0x10000]);
        let (done, count) = fs.macptr(&mut ram, 0x1000, 0, false);
        assert_eq!((done, count), (Done::Status(Some(0x40)), 5), "its end, EOI");
        assert_eq!(&ram.0[0x1000..0x1005], b"hello");
        fs.untalk();
        open(&mut fs, 2, b"NOTES.TXT,S,W");
        assert_eq!(status(&mut fs), "63,FILE EXISTS,00,00");
        open(&mut fs, 2, b"no such");
        assert_eq!(status(&mut fs), "62, FILE NOT FOUND,00,00");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn another_units_calls_are_the_kernals_and_the_folders_the_limit() {
        let root = folder("limit");
        std::fs::create_dir(root.join("sub")).unwrap();
        let mut fs = HostFs::new(&root, &root, None);
        assert_eq!(fs.listen(0x29), Done::NotOurs, "unit 9's");
        assert_eq!(fs.ciout(0), Done::NotOurs, "not listening");
        open(&mut fs, 15, b"CD:..");
        assert_eq!(status(&mut fs), "62, FILE NOT FOUND,00,00");
        open(&mut fs, 15, b"CD:SUB");
        assert_eq!(fs.cwd(), root.join("sub"), "by its name, whatever its case");
        open(&mut fs, 15, b"CD:_");
        assert_eq!(fs.cwd(), root, "CD:\u{2190}, back up");
        open(&mut fs, 15, b"CD://SUB/:..");
        assert_eq!(fs.cwd(), root);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn names_are_matched_whatever_their_case_and_with_wildcards() {
        let root = folder("names");
        for name in ["Alpha.prg", "beta.PRG", "gamma.seq"] {
            std::fs::write(root.join(name), name).unwrap();
        }
        let mut fs = HostFs::new(&root, &root, None);
        let read = |fs: &mut HostFs, name: &[u8]| {
            open(fs, 3, name);
            fs.talk(0x48);
            fs.tksa(0x63);
            let mut ram = Ram(vec![0; 0x10000]);
            let (_, count) = fs.macptr(&mut ram, 0x2000, 0, false);
            fs.untalk();
            String::from_utf8_lossy(&ram.0[0x2000..0x2000 + count as usize]).into_owned()
        };
        assert_eq!(read(&mut fs, b"ALPHA.PRG"), "Alpha.prg");
        assert_eq!(read(&mut fs, b"B*"), "beta.PRG");
        assert_eq!(read(&mut fs, b"G????.SEQ"), "gamma.seq");
        assert_eq!(read(&mut fs, b"0:*"), "Alpha.prg", "the first, by name");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn scratch_takes_paths_several_names_and_wildcards_and_counts_them_as_cmdr_dos() {
        let root = folder("scratch");
        std::fs::create_dir(root.join("sub")).unwrap();
        for name in ["sub/note", "a1", "a2", "b"] {
            std::fs::write(root.join(name), name).unwrap();
        }
        let mut fs = HostFs::new(&root, &root, None);
        open(&mut fs, 15, b"S/sub/:note");
        assert_eq!(status(&mut fs), "01, FILES SCRATCHED,01,00");
        assert!(!root.join("sub/note").exists(), "in its folder");
        open(&mut fs, 15, b"SCRATCH:a*,b");
        assert_eq!(status(&mut fs), "01, FILES SCRATCHED,03,00");
        assert!(!root.join("a1").exists() && !root.join("a2").exists() && !root.join("b").exists());
        open(&mut fs, 15, b"S:gone");
        assert_eq!(
            status(&mut fs),
            "01, FILES SCRATCHED,00,00",
            "none, as CMDR-DOS says"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The names a directory, `spec`, lists, from its entries' quotes; or
    /// the status, if it's not opened.
    fn listed(fs: &mut HostFs, spec: &[u8]) -> Result<Vec<String>, String> {
        open(fs, 0, spec);
        let said = status(fs);
        if !said.starts_with("00") {
            return Err(said);
        }
        fs.talk(0x48);
        fs.tksa(0x60);
        let mut bytes = Vec::new();
        loop {
            let (done, byte) = fs.acptr();
            bytes.push(byte);
            if done != Done::Status(Some(0)) {
                break;
            }
        }
        fs.untalk();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        // Every other piece between quotes is a name; the first, the header.
        Ok(text
            .split('"')
            .skip(1)
            .step_by(2)
            .skip(1)
            .map(|name| name.to_string())
            .collect())
    }

    #[test]
    fn a_directory_lists_the_folder_its_path_names_as_cmdr_dos() {
        let root = folder("dirpath");
        std::fs::create_dir_all(root.join("sub/deeper")).unwrap();
        std::fs::write(root.join("top"), "t").unwrap();
        std::fs::write(root.join("sub/inner"), "i").unwrap();
        let mut fs = HostFs::new(&root, &root, None);
        assert_eq!(status(&mut fs), "73,HOST FS V1.0 X16,00,00");
        assert_eq!(listed(&mut fs, b"$").unwrap(), ["sub", "top"]);
        assert_eq!(
            listed(&mut fs, b"$=L/sub/:").unwrap(),
            [".", "..", "deeper", "inner"],
            "the path's folder, from where it is"
        );
        assert_eq!(listed(&mut fs, b"$/SUB/:IN*").unwrap(), ["inner"]);
        assert_eq!(
            listed(&mut fs, b"$/sub/:*").unwrap(),
            ["deeper", "inner"],
            "a wildcard first, as x16emu has it, not the names starting with ."
        );
        assert_eq!(
            listed(&mut fs, b"$/sub/:=D").unwrap(),
            [".", "..", "deeper"]
        );
        assert_eq!(
            listed(&mut fs, b"$/sub/").unwrap(),
            Vec::<String>::new(),
            "without a colon it's the pattern: nothing's called that"
        );
        assert_eq!(
            listed(&mut fs, b"$/:*").unwrap(),
            ["sub", "top"],
            "/ alone's no path"
        );
        open(&mut fs, 15, b"CD:sub");
        assert_eq!(
            listed(&mut fs, b"$//sub/deeper/:").unwrap(),
            [".", ".."],
            "from the root"
        );
        assert_eq!(listed(&mut fs, b"$=T/deeper/:").unwrap(), [".", ".."]);
        assert_eq!(
            listed(&mut fs, b"$/nope/:*"),
            Err("62, FILE NOT FOUND,00,00".to_string())
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
