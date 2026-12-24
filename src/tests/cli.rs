//! The command line: as the desktop app, Android's game screen and a
//! launcher give it, and what it won't take.

use crate::cli::{Cli, Machine};
use crate::cpu::mos6502::Variant;
use crate::cpu::{Chip, w65c816};
use crate::host::machine::PowerOnRam;
use crate::machines::apple2::video::Monitor;
use crate::machines::region::Region;
use clap::Parser;
use clap::error::ErrorKind;

fn parse(line: &[&str]) -> Cli {
    let args = std::iter::once("cpu_emu").chain(line.iter().copied());
    Cli::try_parse_from(args).unwrap_or_else(|e| panic!("{line:?}: {e}"))
}

fn refused(line: &[&str]) -> ErrorKind {
    let args = std::iter::once("cpu_emu").chain(line.iter().copied());
    Cli::try_parse_from(args).map(|_| ()).unwrap_err().kind()
}

#[test]
fn nothing_but_its_name_is_this_ones_basic() {
    assert!(parse(&[]).machine.is_none());
}

#[test]
fn a_nes_game_as_the_desktop_app_starts_it() {
    let cli = parse(&[
        "nes",
        "/games/Kirby's Adventure (USA).zip",
        "--fast",
        "--ram=random",
        "--region=pal",
        "--console=famicom",
        "--port2=zapper",
        "--pads=4",
        "--window=10,20,640,480",
        "--resume",
        "--no-rewind",
        "--no-drive-light",
        "--no-vsync",
    ]);
    let Some(Machine::Nes {
        rom,
        overscan,
        fast,
        ram,
        region,
        console,
        port2,
        pads,
    }) = cli.machine
    else {
        panic!("not the NES: {cli:?}");
    };
    assert_eq!(rom, "/games/Kirby's Adventure (USA).zip");
    assert_eq!((overscan, fast, ram), (8, true, Some(PowerOnRam::Random)));
    assert_eq!(
        (region.region, console, port2, pads),
        (Some(Region::Pal), Some(true), Some(true), Some(true))
    );
    let host = cli.host;
    assert_eq!(host.window, Some([10, 20, 640, 480]));
    assert!(host.resume && host.no_rewind && host.no_drive_light && host.no_vsync);
    assert!(!host.fullscreen && !host.launched);
}

#[test]
fn a_launchers_line_its_options_anywhere() {
    let cli = parse(&["nes", "--fullscreen", "Game.zip", "--launched", "--fast"]);
    assert!(
        matches!(cli.machine, Some(Machine::Nes { ref rom, fast: true, .. }) if rom == "Game.zip")
    );
    assert!(cli.host.fullscreen && cli.host.launched);
    // As a space, not an equals sign, too.
    let cli = parse(&[
        "atari7800",
        "Game.a78",
        "--region",
        "ntsc",
        "--saves",
        "/data/saves",
    ]);
    assert!(
        matches!(cli.machine, Some(Machine::Atari7800 { region, .. }) if region.region == Some(Region::Ntsc))
    );
    assert_eq!(
        cli.host.saves.as_deref(),
        Some(std::path::Path::new("/data/saves"))
    );
}

#[test]
fn an_apple_with_its_disks_and_cards() {
    let cli = parse(&[
        "apple2e",
        "/library",
        "--unenhanced",
        "/disks/one.dsk",
        "/disks/two.woz",
        "--mockingboards=2",
        "--cpu=w65c02",
        "--monitor=green",
    ]);
    let Some(Machine::Apple2e {
        roms,
        unenhanced,
        apple,
    }) = cli.machine
    else {
        panic!("not a IIe: {cli:?}");
    };
    assert_eq!((roms.as_str(), unenhanced), ("/library", true));
    assert_eq!(apple.disks, ["/disks/one.dsk", "/disks/two.woz"]);
    assert_eq!(
        (apple.mockingboards, apple.cpu),
        (2, Some(Variant::Wdc65C02))
    );
    assert_eq!((apple.monitor, apple.text), (Monitor::Green, false));
    let cli = parse(&["apple2", "plus.rom"]);
    let Some(Machine::Apple2 { apple, .. }) = cli.machine else {
        panic!("not a II+: {cli:?}");
    };
    assert_eq!(
        (apple.mockingboards, apple.cpu, apple.monitor),
        (1, None, Monitor::Colour)
    );
}

#[test]
fn an_x16_game_from_its_folder_its_old_card_moved() {
    let cli = parse(&[
        "x16",
        "/library/x16-rom.bin",
        "--game=/games/Contra.zip",
        "--old-card=/saves/x16/Contra.img",
    ]);
    let Some(Machine::X16 {
        rom,
        game,
        sd,
        fsroot,
        cart,
        old_card,
        ram,
        cpu,
    }) = cli.machine
    else {
        panic!("not the X16: {cli:?}");
    };
    assert_eq!(ram, 512, "as it's sold");
    assert_eq!(cpu, Chip::Mos6502(Variant::Wdc65C02), "as it's sold");
    assert_eq!(rom.as_deref(), Some("/library/x16-rom.bin"));
    assert_eq!(game.as_deref(), Some("/games/Contra.zip"));
    assert_eq!(old_card.as_deref(), Some("/saves/x16/Contra.img"));
    assert_eq!((sd, fsroot, cart), (None, None, None));
    let cli = parse(&["x16", "--fsroot=/home/me/x16", "--ram=2048"]);
    let Some(Machine::X16 { fsroot, ram, .. }) = cli.machine else {
        panic!("not the X16: {cli:?}");
    };
    assert_eq!((fsroot.as_deref(), ram), (Some("/home/me/x16"), 2048));
    let cli = parse(&["x16", "--cpu=65c816"]);
    let Some(Machine::X16 { cpu, .. }) = cli.machine else {
        panic!("not the X16: {cli:?}");
    };
    assert_eq!(cpu, Chip::W65C816(w65c816::Variant::W65C816S));
}

#[test]
fn an_x16_cartridge_in_its_slot() {
    let cli = parse(&["x16", "--cart=/carts/Game.crt", "--sd=/cards/X16.img"]);
    let Some(Machine::X16 { cart, sd, game, .. }) = cli.machine else {
        panic!("not the X16: {cli:?}");
    };
    assert_eq!(cart.as_deref(), Some("/carts/Game.crt"));
    assert_eq!((sd.as_deref(), game), (Some("/cards/X16.img"), None));
}

#[test]
fn the_apps_own_errands() {
    assert!(matches!(parse(&["pads"]).machine, Some(Machine::Pads)));
    assert!(matches!(
        parse(&["controllers"]).machine,
        Some(Machine::Controllers { save: false })
    ));
    assert!(matches!(
        parse(&["controllers", "--save"]).machine,
        Some(Machine::Controllers { save: true })
    ));
    assert!(matches!(parse(&["facts"]).machine, Some(Machine::Facts)));
    assert!(matches!(
        parse(&["roms", "/library"]).machine,
        Some(Machine::Roms { .. })
    ));
}

#[test]
fn what_it_wont_take() {
    assert_eq!(
        refused(&["nes", "Game.zip", "--region=secam"]),
        ErrorKind::InvalidValue
    );
    assert_eq!(
        refused(&["nes", "Game.zip", "--overscan=40"]),
        ErrorKind::ValueValidation
    );
    assert_eq!(refused(&["nes"]), ErrorKind::MissingRequiredArgument);
    assert_eq!(
        refused(&["apple2", "plus.rom", "--mockingboards=3"]),
        ErrorKind::ValueValidation
    );
    assert_eq!(
        refused(&["nes", "Game.zip", "--window=1,2,3"]),
        ErrorKind::ValueValidation
    );
    assert_eq!(
        refused(&["gameboy", "Tetris.gb"]),
        ErrorKind::InvalidSubcommand
    );
}
