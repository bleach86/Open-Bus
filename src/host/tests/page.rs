//! A web page as a display, on any machine: here the NES, with a window
//! that's only memory. Its picture as a canvas has it, its sound taken,
//! what's pressed given; and the same machine going on from a state.

#[cfg(test)]
mod tests {
    use crate::cpu::Cpu;
    use crate::cpu::DEFAULT_CLOCK_HZ;
    use crate::cpu::mos6502::Mos6502;
    use crate::cpu::mos6502::Variant;
    use crate::host::machine::Machine;
    use crate::host::page::{Page, Shared};
    use crate::host::run::Host;
    use crate::machines::nes::Nes;
    use crate::machines::nes::cartridge::Cartridge;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn host() -> (Host<Mos6502<Nes>>, Rc<RefCell<Shared>>) {
        let mut image = b"NES\x1A\x01\x01".to_vec();
        image.extend([0; 10]);
        image.extend([0xEA; 0x4000 + 0x2000]);
        let mut nes = Nes::new(Cartridge::new(&image).unwrap());
        nes.name = "Test".to_string();
        let mut cpu = Mos6502::with_bus(nes, Variant::Nmos6502, DEFAULT_CLOCK_HZ);
        cpu.reset();
        let page = Rc::new(RefCell::new(Shared::default()));
        let state = std::env::temp_dir().join("cpu_emu_no_page_state");
        (Host::new(cpu, Box::new(Page(page.clone())), state), page)
    }

    /// The page asks the server after its files, as a browser left to itself
    /// won't, and its service worker keeps them for it offline: one left out
    /// of their list, shell.js's, could go on being an old one, or missing.
    /// But for shell.js, which the page loads itself and the worker keeps by
    /// name, and the worker, sw.js, which the browser asks after itself.
    #[test]
    fn the_page_asks_after_every_file_of_its_own() {
        let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web");
        let shell = std::fs::read_to_string(web.join("shell.js")).unwrap();
        for entry in std::fs::read_dir(&web).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            if (name.ends_with(".js") || name.ends_with(".css"))
                && !["shell.js", "sw.js"].contains(&name.as_str())
            {
                assert!(
                    shell.contains(&format!("'{name}'")),
                    "{name} isn't in shell.js's list"
                );
            }
        }
        let page = std::fs::read_to_string(web.join("index.html")).unwrap();
        let worker = std::fs::read_to_string(web.join("sw.js")).unwrap();
        assert!(
            page.contains(r#"<script src="shell.js">"#),
            "the page doesn't load shell.js"
        );
        assert!(
            worker.contains("'shell.js'"),
            "the worker doesn't keep shell.js"
        );
    }

    #[test]
    fn its_picture_is_a_canvass_and_its_sound_is_kept() {
        let (mut host, page) = host();
        host.frame();
        let page = page.borrow();
        assert_eq!((page.width, page.height), (256, 240));
        assert_eq!(page.pixels.len(), 256 * 240 * 4);
        assert!(
            page.pixels.chunks(4).all(|dot| dot[3] == 0xFF),
            "a dot not opaque"
        );
        assert!(!page.samples.is_empty(), "no sound kept");
        assert_eq!(page.title, "NES   Test");
    }

    #[test]
    fn a_dots_bytes_are_red_green_and_blue_in_that_order() {
        use crate::host::display::Display;
        let page = Rc::new(RefCell::new(Shared::default()));
        Page(page.clone()).show(&[0x123456], 1, 1);
        assert_eq!(page.borrow().pixels, [0x12, 0x34, 0x56, 0xFF]);
    }

    #[test]
    fn what_the_page_is_told_reaches_the_machine() {
        let (mut host, page) = host();
        page.borrow_mut().gamepads[0].start = true;
        page.borrow_mut().gamepads[1].b = true;
        host.frame();
        assert!(
            host.cpu.memory_mut().gamepads[0].start,
            "the gamepad not given"
        );
        assert!(
            host.cpu.memory_mut().gamepads[1].b,
            "the second gamepad not given"
        );
        page.borrow_mut().reset = true;
        host.frame();
        let pc = host.cpu.pc();
        host.frame();
        assert_eq!(host.cpu.pc(), pc, "the CPU ran, Reset held");
        assert_eq!(host.cpu.memory().title(), "NES   Test");
    }

    /// Fingers on the picture are the pointer while they're used, a
    /// trackpad's, gone on from where the mouse had it; the mouse's again
    /// as soon as it's used.
    #[test]
    fn fingers_are_the_pointer_till_the_mouse_is_used() {
        use crate::host::clock;
        use crate::host::display::{Display, Pointer};
        use crate::host::fingers::Way;
        let shared = Rc::new(RefCell::new(Shared::default()));
        let page = Page(shared.clone());
        let mouse = Pointer {
            at: Some((10.0, 20.0)),
            buttons: [false, false],
        };
        shared.borrow_mut().pointer = mouse;
        {
            let page = &mut shared.borrow_mut();
            let at = page.pointer.at;
            page.fingers.start_at(at);
            page.touching = true;
            let now = clock::seconds();
            page.fingers
                .down(Way::Trackpad, 1, (300.0, 300.0), (640.0, 480.0), now);
            page.fingers
                .moved(Way::Trackpad, 1, (308.0, 300.0), (8.0, 0.0));
        }
        assert_eq!(page.pointer().at, Some((20.0, 20.0)), "from the mouse's");
        shared.borrow_mut().touching = false;
        assert_eq!(page.pointer(), mouse);
    }
}
