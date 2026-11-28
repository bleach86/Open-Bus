//! An X16 game as it's played from its folder: a zip unpacked beside it,
//! out of the one folder holding it all, and again only what's not there;
//! its program, and the folder it's run from; a whole card's, from in its
//! folder; one with an AUTOBOOT.X16, by it; a program alone, or its game
//! folder's; and a card Open Bus made for it before, what the game saved on
//! it moved into its folder, the card gone.

#[cfg(test)]
mod tests {
    use crate::host::clock;
    use crate::host::zip::stored;
    use crate::machines::x16::card;
    use crate::machines::x16::game::{Played, move_card, played};
    use std::path::PathBuf;

    /// A folder of its own for a test, empty.
    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("cpu_emu_{}_x16game_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    const PROGRAM: &[u8] = &[0x01, 0x08, 0, 0];

    #[test]
    fn a_zip_is_unpacked_beside_it_and_played_from_there_its_changes_kept() {
        let root = folder("zip");
        let zip = root.join("Galaxy.zip");
        let files: &[(&str, &[u8])] = &[
            ("galaxy/GALAXY.PRG", PROGRAM),
            ("galaxy/ships.bin", b"ships"),
            ("galaxy/levels/one.bin", b"one"),
        ];
        std::fs::write(&zip, stored(files)).unwrap();
        let game = root.join("Galaxy");
        assert_eq!(
            played(&zip).unwrap(),
            Played {
                root: game.clone(),
                start_in: game.clone(),
                program: Some(game.join("GALAXY.PRG")),
            }
        );
        assert_eq!(std::fs::read(game.join("levels/one.bin")).unwrap(), b"one");
        std::fs::write(game.join("ships.bin"), b"changed").unwrap();
        std::fs::remove_file(game.join("levels/one.bin")).unwrap();
        std::fs::write(game.join("SCORES"), b"saved").unwrap();
        played(&zip).unwrap();
        assert_eq!(std::fs::read(game.join("ships.bin")).unwrap(), b"changed");
        assert_eq!(std::fs::read(game.join("levels/one.bin")).unwrap(), b"one");
        assert_eq!(std::fs::read(game.join("SCORES")).unwrap(), b"saved");
        // A new version of the zip: its files in place of older ones.
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
        let files: &[(&str, &[u8])] = &[
            ("galaxy/GALAXY.PRG", &[0x01, 0x08, 2, 0]),
            ("galaxy/ships.bin", b"ships 2"),
        ];
        std::fs::write(&zip, stored(files)).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&zip)
            .unwrap()
            .set_modified(later)
            .unwrap();
        played(&zip).unwrap();
        assert_eq!(
            std::fs::read(game.join("GALAXY.PRG")).unwrap(),
            [0x01, 0x08, 2, 0]
        );
        assert_eq!(std::fs::read(game.join("ships.bin")).unwrap(), b"ships 2");
        assert_eq!(
            std::fs::read(game.join("SCORES")).unwrap(),
            b"saved",
            "the game's own"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_whole_cards_program_is_run_from_its_folder_and_an_autoboot_by_itself() {
        let root = folder("card");
        let zip = root.join("veranda-sdcard.zip");
        let files: &[(&str, &[u8])] = &[
            ("VERANDA/VERANDA.PRG", PROGRAM),
            ("VERANDA/HELP.PRG", PROGRAM),
            ("DOCUMENTS/README.TXT", b"read me"),
        ];
        std::fs::write(&zip, stored(files)).unwrap();
        let game = root.join("veranda-sdcard");
        let found = played(&zip).unwrap();
        assert_eq!(found.root, game);
        assert_eq!(found.start_in, game.join("VERANDA"));
        assert_eq!(
            found.program,
            Some(game.join("VERANDA/VERANDA.PRG")),
            "its name's"
        );
        let booted = root.join("Booted.zip");
        let files: &[(&str, &[u8])] = &[("AUTOBOOT.X16", PROGRAM), ("GAME.PRG", PROGRAM)];
        std::fs::write(&booted, stored(files)).unwrap();
        let found = played(&booted).unwrap();
        assert_eq!((found.program, found.start_in), (None, root.join("Booted")));
        let nothing = root.join("Nothing.zip");
        std::fs::write(&nothing, stored(&[("README.TXT", b"no program")])).unwrap();
        assert!(played(&nothing).unwrap_err().contains("no program"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_program_among_others_games_is_itself_and_in_its_games_folder_the_folders() {
        let root = folder("program");
        let nes = root.join("nes");
        std::fs::create_dir_all(&nes).unwrap();
        std::fs::write(nes.join("STRAY.PRG"), PROGRAM).unwrap();
        std::fs::write(nes.join("Game.nes"), b"NES\x1A").unwrap();
        let found = played(&nes.join("STRAY.PRG")).unwrap();
        assert_eq!(
            (found.root, found.program),
            (nes.clone(), Some(nes.join("STRAY.PRG")))
        );
        let contra = root.join("x16-contra");
        std::fs::create_dir_all(&contra).unwrap();
        std::fs::write(contra.join("CONTRA.PRG"), PROGRAM).unwrap();
        std::fs::write(contra.join("A-TITLE.PRG"), PROGRAM).unwrap();
        let found = played(&contra.join("A-TITLE.PRG")).unwrap();
        assert_eq!(found.program, Some(contra.join("CONTRA.PRG")), "its name's");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The card Open Bus made for the game in `game` (a folder), with what
    /// the game wrote on it, `saved`: its files changed or new.
    fn old_card(game: &std::path::Path, saved: &[(&str, &[u8])]) -> Vec<u8> {
        let files = crate::machines::x16::game_files(game).unwrap();
        let name = crate::machines::x16::game_name(game);
        let made = card::game(&name, files).unwrap();
        let fingerprint = card::fingerprint(&made.files);
        let mut on = made.files.clone();
        for (path, bytes) in saved {
            on.retain(|(already, _)| already != path);
            on.push((path.to_string(), bytes.to_vec()));
        }
        on.push(("FILES/shared.txt".to_string(), b"shared".to_vec()));
        let mut image = card::card(&on, clock::now()).unwrap();
        card::stamp(&mut image, fingerprint);
        image
    }

    #[test]
    fn what_a_game_saved_on_its_old_card_is_moved_into_its_folder() {
        let root = folder("moved");
        let game = root.join("Wumpus");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("WUMPUS.PRG"), PROGRAM).unwrap();
        std::fs::write(game.join("SCORES.DAT"), b"nobody").unwrap();
        let image = old_card(&game, &[("SCORES.DAT", b"me 100"), ("SAVE1", b"saved")]);
        let card_at = root.join("Wumpus.img");
        std::fs::write(&card_at, image).unwrap();
        move_card(&card_at, Some(&game.join("WUMPUS.PRG")), &game).unwrap();
        assert!(!card_at.exists(), "the card gone");
        assert_eq!(std::fs::read(game.join("SCORES.DAT")).unwrap(), b"me 100");
        assert_eq!(std::fs::read(game.join("SAVE1")).unwrap(), b"saved");
        assert!(
            !game.join("AUTOBOOT.X16").exists(),
            "not the one made for it"
        );
        assert!(!game.join("FILES").exists(), "not the X16's files");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_games_changed_since_its_card_only_what_its_folder_hasnt_is_moved() {
        let root = folder("changed");
        let game = root.join("Wumpus");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("WUMPUS.PRG"), PROGRAM).unwrap();
        std::fs::write(game.join("SCORES.DAT"), b"nobody").unwrap();
        let image = old_card(&game, &[("SCORES.DAT", b"me 100"), ("SAVE1", b"saved")]);
        // A new version of the game, since.
        std::fs::write(game.join("WUMPUS.PRG"), [0x01, 0x08, 2, 0]).unwrap();
        let card_at = root.join("Wumpus.img");
        std::fs::write(&card_at, image).unwrap();
        move_card(&card_at, Some(&game.join("WUMPUS.PRG")), &game).unwrap();
        assert_eq!(std::fs::read(game.join("SCORES.DAT")).unwrap(), b"nobody");
        assert_eq!(
            std::fs::read(game.join("WUMPUS.PRG")).unwrap(),
            [0x01, 0x08, 2, 0]
        );
        assert_eq!(std::fs::read(game.join("SAVE1")).unwrap(), b"saved");
        // A card someone else made is left as it is.
        let theirs = root.join("theirs.img");
        let mut image = card::card(&[("A".to_string(), b"a".to_vec())], clock::now()).unwrap();
        let boot = u32::from_le_bytes(image[454..458].try_into().unwrap()) as usize * 512;
        image[boot + 3..boot + 11].copy_from_slice(b"mkfs.fat");
        assert_eq!(card::made(&image), card::Made::Other);
        std::fs::write(&theirs, &image).unwrap();
        move_card(&theirs, None, &game).unwrap();
        assert!(theirs.exists() && !game.join("A").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
