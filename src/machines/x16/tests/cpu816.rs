//! The X16 with a 65C816 in its socket, on its own ROM (R49, roms/x16/, as
//! tools/fetch-x16-rom puts it there; without one these fail): booted to
//! BASIC and typed to; a program saved to device 8's folder and loaded
//! back, the KERNAL called in emulation mode, as BASIC calls it; and a
//! file loaded by a routine that calls the KERNAL in native mode, as R49's
//! KERNAL says native code may (M and X 1, S in page 1, D 0), its
//! interrupts native ones as it loads.

#[cfg(test)]
mod tests {
    use crate::cpu::bus::Bus;
    use crate::host::machine::{Input, Machine};
    use crate::host::processor::{Processor, Socket};
    use crate::machines::x16::{self, Cpu, X16};
    use std::path::{Path, PathBuf};

    /// A folder of its own for a test, empty.
    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("cpu_emu_{}_816_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// The X16 with its ROM and a 65C816, device 8 the folder `root`.
    fn booting(root: &Path) -> Socket<X16> {
        let rom = x16::rom_file().expect("no X16 ROM in roms/x16/: run tools/fetch-x16-rom");
        let mut cpu = x16::build(&rom.to_string_lossy(), None, None).unwrap();
        cpu.memory.share_folder(root, root, None);
        let socket = x16::fitted(cpu, Cpu::W65C816);
        assert!(matches!(socket, Socket::W65C816(_)));
        socket
    }

    fn frames(cpu: &mut Socket<X16>, frames: usize) {
        for _ in 0..frames {
            cpu.memory_mut().input(Input::default());
            cpu.run_frame();
        }
    }

    fn screen(cpu: &Socket<X16>) -> String {
        cpu.memory().screen_text().unwrap_or_default()
    }

    #[test]
    fn with_a_65c816_it_boots_to_basic_and_basic_is_typed_to() {
        let root = folder("boot");
        let mut cpu = booting(&root);
        frames(&mut cpu, 300);
        let text = screen(&cpu);
        assert!(text.contains("COMMANDER X16 BASIC"), "the screen:\n{text}");
        assert!(text.ends_with("READY."), "the screen:\n{text}");
        cpu.memory_mut().type_text("print 6*7\n");
        frames(&mut cpu, 120);
        let text = screen(&cpu);
        assert!(
            text.ends_with("PRINT 6*7\n 42\n\nREADY."),
            "the screen:\n{text}"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn with_a_65c816_a_program_is_saved_to_the_folder_and_loaded_back() {
        let root = folder("save");
        let mut cpu = booting(&root);
        frames(&mut cpu, 300);
        cpu.memory_mut().type_text("10 print 6*7\nsave\"answer\"\n");
        frames(&mut cpu, 60);
        let saved = std::fs::read(root.join("ANSWER")).unwrap();
        assert_eq!(&saved[..2], &[0x01, 0x08], "a program, at $0801");
        cpu.memory_mut().type_text("new\nload\"answer\"\nrun\n");
        frames(&mut cpu, 60);
        let text = screen(&cpu);
        assert!(text.ends_with("RUN\n 42\n\nREADY."), "the screen:\n{text}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_kernal_called_in_native_mode_loads_from_the_folder() {
        let root = folder("native");
        let data: Vec<u8> = (1..=16).collect();
        let mut file = vec![0x00, 0x20]; // to $2000
        file.extend(&data);
        std::fs::write(root.join("DATA"), &file).unwrap();
        let mut cpu = booting(&root);
        frames(&mut cpu, 300);

        // At $1000, run by SYS: native mode, M and X 1; SETNAM "DATA" (at
        // $1040), SETLFS 1,8,1 (to the file's own address), LOAD; P after
        // it at $1030; back to emulation mode, and RTS.
        #[rustfmt::skip]
        let routine: [u8; 35] = [
            0x18, 0xFB, 0xE2, 0x30,             // CLC XCE SEP #$30
            0xA9, 0x04, 0xA2, 0x40, 0xA0, 0x10, // LDA #4 LDX #<name LDY #>name
            0x20, 0xBD, 0xFF,                   // JSR SETNAM
            0xA9, 0x01, 0xA2, 0x08, 0xA0, 0x01, // LDA #1 LDX #8 LDY #1
            0x20, 0xBA, 0xFF,                   // JSR SETLFS
            0xA9, 0x00, 0x20, 0xD5, 0xFF,       // LDA #0 JSR LOAD
            0x08, 0x68, 0x8D, 0x30, 0x10,       // PHP PLA STA $1030
            0x38, 0xFB, 0x60,                   // SEC XCE RTS
        ];
        let x16 = cpu.memory_mut();
        for (at, &byte) in (0x1000..).zip(&routine) {
            x16.write(at, byte);
        }
        for (at, &byte) in (0x1040..).zip(b"DATA") {
            x16.write(at, byte);
        }
        x16.write(0x1030, 0xFF);
        x16.type_text("sys 4096\n");
        frames(&mut cpu, 120);

        let text = screen(&cpu);
        assert!(
            text.ends_with("SEARCHING FOR DATA\nLOADING FROM $2000 TO $2010\nREADY."),
            "the screen:\n{text}"
        );
        let x16 = cpu.memory_mut();
        let p = x16.read(0x1030);
        assert_eq!(
            p & 0x31,
            0x30,
            "P ${p:02X}: M and X 1, carry clear, no error"
        );
        let loaded: Vec<u8> = (0x2000..0x2010).map(|at| x16.read(at)).collect();
        assert_eq!(loaded, data, "the file at $2000");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
