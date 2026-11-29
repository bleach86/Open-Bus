# The machines

What each machine needs, how to play it, and what's missing. The
[README](../README.md) lists the keys every machine shares.

In the app, everything here is also in the game's menu: press F1 (Ctrl+Shift+F1
on the Commander X16, Skink and BASIC), or tap Select and Start together on a
gamepad.

## Files you add

Open Bus comes with no games, BIOS files or system ROMs. In the app, add
system files under Settings → System. It recognises them by their contents,
not their names, so MAME's zips and differently named dumps work. System
files in a folder you add are picked up when you add it, or, if they arrive
later, the next time the folders are looked through, which the app does
each time it starts. From the
command line, put them where each section below says.

| For                    | File                                                              |
| ---------------------- | ----------------------------------------------------------------- |
| Apple II+              | The II+ ROM, whole or as its six 2K chips                         |
| Apple IIe              | The IIe's ROMs, original or enhanced                              |
| Apple disks            | The Disk II card's two ROMs (341-0027 and 341-0028)               |
| Famicom Disk System    | `disksys.rom`                                                     |
| Atari 7800 high scores | `highscre.bin` (optional)                                         |
| Commander X16          | `rom.bin` from an official release. The desktop app can fetch it. |

## Where saves go

Saves are kept in the app's own folder, never in your game folders, laid out
by system, as a MiSTer keeps them:

```
saves/nes/Super Mario Bros. 3 (USA).srm       what the game saves
states/nes/Super Mario Bros. 3 (USA).state    a save state (F2)
states/nes/Super Mario Bros. 3 (USA).resume   where it was left off
```

The Commander X16's drive is a folder, as on x16emu, and what an X16 program
writes goes in its own folder, next to its other files (below). A zipped X16
game is unpacked into a folder of its own in `saves/x16`, never into your
library.

By default the `saves` and `states` folders are in:

| System  | Folder                                              |
| ------- | --------------------------------------------------- |
| Linux   | `~/.local/share/app.openbus.desktop`                |
| macOS   | `~/Library/Application Support/app.openbus.desktop` |
| Windows | `%APPDATA%\app.openbus.desktop`                     |
| Android | the app's own storage                               |

**Settings → Saves** moves them somewhere else, shows how many of each kind
there are, and clears a kind. A game's details list its own saves, each to be
deleted. From the command line, `--saves FOLDER` keeps them under another
folder, and `cpu_emu saves` lists or clears them.

Saves are named by the game's file, without its extension. Two games with the
same name in different folders share their saves. Saves left beside games by
older versions are still loaded.

Disks are different: an Apple II disk or hard disk, or an SD card you give the
X16, is written back into its own image, as the real hardware writes to its
disk.

## NES and Famicom

Cartridges are `.nes` files (iNES or NES 2.0), or zips of one. Disk System
games are `.fds`.

- **NES or Famicom.** The game's name, or the database, decides. The two
  differ in small ways that a few games notice: how the PPU starts up and
  resets, and the Famicom's second controller staying connected next to a
  Zapper. Override with Console in the game's settings, or `--console`.
- **NTSC or PAL.** Taken from the name, such as "(Europe)" or "(E)". Override
  with `--region`.
- **The Zapper.** Plugged in for games known to use it. Aim with the mouse
  and click to fire, or on a touch screen, tap the picture where you want to
  shoot. Override with Port 2 in the game's settings, or
  `--port2`.
- **The Disk System.** It needs `disksys.rom`. F9 (or Change Disk Side in the
  menu) flips the disk. What a game writes to its disk is saved like battery
  RAM.
- **Bad headers.** Mesen's game database corrects them, so most mislabelled
  ROMs just work.
- **Performance mode** (Settings → NES, or `--fast`) draws a line at a time,
  for slow computers. A few raster effects won't be exact.
- **RAM at power-on** (Settings → NES, or `--ram`) defaults to all $FF. A few
  games behave differently with other values, as they do on real consoles.

**Not yet supported:**

- Konami's VRC7 (mapper 85): Lagrange Point, and Tiny Toon Adventures 2 in
  Japan. It needs an FM synth.
- Sachen's 8259C board (mapper 139).
- Peripheral-only games: karaoke (mapper 188) and Oeka Kids (mapper 96).
- The speech chip on some Jaleco boards. Those games play, but without their
  voice clips.

**Not a bug:** Kyuukyoku Harikiri Koushien shows a "tournament called off"
message the first time it runs, with its save RAM blank. Press Reset once
and it starts normally, as on a real cartridge.

## Apple II+ and IIe

The machine is chosen from the library's Apple shelf, or with `apple2`
(II+) or `apple2e` (enhanced IIe; `--unenhanced` for the original).

- **Disks.** `.dsk`, `.do`, `.po`, `.nib` and `.woz`, or a folder or `.m3u`
  playlist of them. The first goes in drive 1. F9 and F10 move drives 1 and 2
  to their next disk. Copy-protected disks need `.woz` (or `.nib`) images.
- **Hard disks.** `.hdv`, `.2mg`, or a `.po` too big for a floppy, up to two
  32MB volumes. The card is in slot 7 and boots first.
- **Cards.**
  - Slot 1: a clock card, so ProDOS knows the date.
  - Slot 2: a Super Serial Card with a modem (below).
  - Slots 4 and 5: Mockingboard sound cards, one by default.
  - Slot 6: the Disk II.
- **Joystick.** A gamepad's stick or D-pad, with A and B as its buttons. On a
  keyboard, use the numeric keypad: 8, 2, 4 and 6 to move, 0 and . for the
  buttons, which the Alt keys (Open Apple and Closed Apple) press too. On a
  phone or tablet in landscape, an on-screen stick, pushed as far as your
  finger goes, with buttons 0 and 1.
- **Monitor.** F8 cycles colour, white, green and amber.
- **Reset.** F12 is the Reset key. Ctrl+Shift+V pastes text in as typing, and
  Ctrl+Shift+C copies the text screen.
- **Touch screens.** In portrait, Android's keyboard with two rows above it:
  Esc, Tab, Ctrl (tap for the next key, tap twice to hold), the arrows,
  Delete, Open Apple and Closed Apple (held while you touch them), and Reset,
  which only presses once you've held it for half a second.
- **CPU.** `--cpu` swaps in a different 6502 family chip, for software that
  wants one.

### The modem

The serial card's modem dials internet addresses instead of phone numbers, as
a WiFi modem does, so terminal programs can reach the BBSes still running
today. In a terminal program set to 9600 baud, 8N1:

```
ATDT bbs.example.org:23
```

Port 23 (telnet) is assumed if none is given. `+++` returns to command mode
and `ATH` hangs up. The web version can't open network connections, so there
the modem never connects.

## Atari 2600

`.a26` or `.bin` files, or zips of one. The bank-switching scheme, NTSC or
PAL, and the controllers are worked out from the game, using Stella's game
properties.

- **Controllers.** Joystick, paddles (the mouse), driving controller or
  keypad, chosen per game. One keypad is the keyboard's 1 to 9, \*, 0 and #.
  With two, the left is 123, QWE, ASD and ZXC, and the right is 890, IOP, KL;
  and ,./.
- **Console switches.** Start is Reset and Select is Select. F7 and F8 flip
  the left and right difficulty switches, and F9 the colour/black-and-white
  switch.
- **Supercharger.** Starpath tape games load without the Supercharger's BIOS,
  using Stella's stand-in.

## Atari 7800

`.a78` files, or zips of one. 2600 games run too, as the 7800 plays them.

- **POKEY sound** is on for cartridges that carry one.
- **Light gun games** aim with the mouse.
- **Console switches.** F7 and F8 are the difficulty switches, and F9 is
  Pause.
- **High Score Cartridge.** With `highscre.bin` added, games that support it
  keep their high score tables. The scores are shared by all games, as on the real
  cartridge, and loading a save state doesn't change them. It's left out for
  Xenophobe and Scrapyard Dog, which would overwrite it.

## Commander X16

It needs the X16's `rom.bin` from an
[official release](https://github.com/X16Community/x16-rom/releases). The
desktop app can download it. On the command line it's read from `roms/x16/`.

- **Its drive is a folder.** As in x16emu, device 8 is a folder on your
  computer, not a card image: `LOAD`, `SAVE`, `OPEN`, the `$` directory and
  DOS commands like `CD`, `MD`, `RD`, `R` and `S` work on the folder's own
  files, with names matched whatever their case, as FAT matches them. A
  file the X16 writes is a normal file you can open, and one you put in the
  folder is on the X16, even while it's running.
- **Games.** A folder, a `.PRG`, or a `.zip`. A game's folder is its drive:
  its program is loaded and run, as x16emu's `-prg` and `-run` do, and what
  it saves (high scores, a terminal's downloads) goes in that folder, next to
  its other files. A `.PRG` on its own uses the folder it's in. A zip is
  unpacked the first time you play it, into a folder of the same name in
  `saves/x16` (Settings → Saves → Open the X16's folder), and played from
  there; your library isn't touched, and the shelf still shows the zip. If you
  replace the zip with a newer version, its files replace the older copies in
  the folder, and what the game wrote is kept. A zip of a whole card's folders,
  with no program at its top (Veranda's SD-card zip, say), runs the program
  in the nearest folder, from inside that folder. A game with its own
  `AUTOBOOT.X16` is started by it, as the ROM starts one. If the folder can't
  be written, say a read-only share, a save gets the DOS error WRITE PROTECT
  ON, as a locked card does.
- **Games played from cards before.** Open Bus used to give each X16 game an
  SD card image of its own. The first time you play such a game now, what it
  saved on its card is moved into its folder and the card is deleted.
- **Cartridges.** A `.crt`, the cartridge file x16emu reads and its `makecart`
  tool makes, goes on the X16's shelf too. It's plugged into the cartridge
  slot, in banks 32 to 255, and the X16 boots from it as the real one does
  when it finds `CX16` at the start of bank 32. Its ROM, RAM and NVRAM banks
  work as x16emu has them. What its NVRAM holds is kept like a NES game's
  save, as `saves/x16/GAME.srm`, in the same layout as x16emu's `.nvram` file.
  A cartridge plays with BASIC's folder as its drive. On the command line,
  `--cart FILE` plugs in a `.crt`, or a plain image of the banks from 32
  (x16emu's `-cartbin`), which is all RAM.
- **BASIC.** Started with no game, or with a cartridge, the X16's drive is
  `saves/x16/BASIC`; on the command line, `--fsroot FOLDER` (x16emu's
  `-fsroot`) names another.
- **Memory.** 512K of banked RAM, as the X16 is sold, or 1M, 1.5M or 2M, as a
  board can be fitted: in Settings → Commander X16, or a game's own in its
  details; on the command line, `--ram KB` (x16emu's `-ram`).
- **CPU.** The 65C02 it's sold with, or a 65C816 in its place, as the board
  takes one: in Settings → Commander X16, or a game's own in its details; on
  the command line, `--cpu 65c816` (x16emu's `-c816`). R49's KERNAL finds the
  65C816 and runs on it; the board doesn't latch its bank byte, so its 16M is
  the X16's 64K over again. Software using the 65C02's bit instructions (RMB,
  SMB, BBR, BBS), which the 65C816 hasn't, doesn't run on it, as on a real
  one. A state saved with one CPU isn't loaded with the other.
- **SD card.** `--sd IMAGE` uses a card image of your own as the drive in
  place of a folder, written back as the machine writes to it, as x16emu's
  `-sdcard` does. `tools/make-x16-sd` makes one or adds files to it.
- **Keyboard.** Keys go to the X16 by position, so its own layout applies.
  Pasted text is typed in.
- **Mouse.** Click the picture to capture the mouse, and press Ctrl+M to let it
  go. On a touch screen the picture is a trackpad: drag a finger to move the
  pointer, tap to click, tap with two fingers to right-click, and tap then hold
  and drag to drag.
- **Controllers.** Gamepads are its SNES controllers 1 and 2, their buttons
  where a SNES pad's are: the bottom one B, the right A, the left Y and the top
  X, the shoulders L and R.
- **Function keys.** F1 to F12 are the X16's. Open Bus's own are behind
  Ctrl+Shift: Ctrl+Shift+F1 for the menu, Ctrl+Shift+F12 to reset.
- **Clock.** It starts from the host's time and keeps real time after that,
  even when the emulator runs fast. Its NVRAM is kept with your saves.
- **Network card.** TexElec's Serial & ESP32 Network Card is in its expansion
  slot, at `$9FE0` (below).

**Not yet supported:** NTSC and 240p video output. VGA output works.

### The network card

The card has two 16550 UARTs. The one at `$9FE0` goes to its WiFi modem, and
the one at `$9FE8` is its RS-232 port, with nothing plugged in. The modem runs
Zimodem's commands, as the real card's ESP32 does, and its WiFi is your
computer's network, so there's nothing to set up.

[ROMTERM](https://texelec.com/product/commander-x16-serial-network-card/),
David Murray's terminal for the card, finds it by itself: press Return at its
setup screen to keep 115,200 baud and port `$9FE0`, then dial:

```
atdt"bbs.example.org:23"
```

The address goes in quotes. `atdt` speaks telnet, which most BBSes want, and
`atd` opens a plain TCP connection. `+++` hangs up, as it does on Zimodem.
`ati` says which modem it is. Programs that use the card directly, such as
[x16net](https://github.com/retrodores/x16net), work too.

In the desktop and Android apps, the X16's shelf always has
[busterm](https://github.com/bleach86/busterm), an open-source BBS terminal
for the card. The first time you choose it, the app offers to download its
latest release from GitHub into the library. When a newer one comes out, the
app offers it the next time you start busterm. busterm's downloads and
uploads go through the `FILES` folder in its own folder, `saves/x16/BUSTERM`.

Zimodem's phone book keeps places by number, so you can dial a BBS without
typing its address each time. Save one once, with `t` before the quote for
telnet:

```
atpt"1=bbs.example.org:23,Example BBS"
```

Then `atd1` dials it. `atp` lists what's saved, `atp?` lists it with the notes,
and `atp"1=delete"` removes one. Numbers can have up to 9 digits. The phone book
is kept with the X16's saves, in `zphonebook.txt`, so every X16 game shares it.
Unlike Zimodem, `at&f` leaves it alone.

Programs that keep several connections open at once, such as
[Veranda](https://github.com/veranda-x16/veranda)'s Gemini, Gopher, FTP and
chat programs, use Zimodem's command-mode connections, and those work too:
`atc"host:port"` connects and stays in command mode, `att` sends, and each XON
brings back a packet of what's come. `atcs"host:port"` makes the connection
over TLS, which Gemini and HTTPS need. As on the real card, the modem does the
encryption and doesn't check the server's certificate.

Zimodem's other extras aren't there: listening for calls, `AT&G` downloads, SSH
and PETSCII translation. The web version can't open network connections, so
there the modem never connects.

## Skink and BASIC

Skink is a small 6502 computer designed for this project, built to run the
GeckOS operating system: 80×25 text, a 6522 VIA, a 6551 serial chip, and a
floppy image. It boots `roms/skink/rom.bin` and uses `roms/skink/geckos.img`
when it's there.

BASIC is a bare 6502 at 1 MHz running Microsoft BASIC in your terminal. Build
its ROM with `tools/fetch-msbasic`. Letters you type come out in upper case,
as on the machines BASIC first ran on. Ctrl-C stops a program. `QUIT` (or
`Q`) at BASIC's prompt, or Ctrl-D, turns the machine off.

Both are mostly for development, and aren't in the library.
