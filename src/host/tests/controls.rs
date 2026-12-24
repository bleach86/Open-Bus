//! What's mapped: each controller's own, for each system and for the app;
//! the defaults, by where the buttons are; what's printed on them, by their
//! maker; changing one; and keeping them.
//!
//! Where a pad's buttons are, by SDL's names for them with its labels off:
//! `a` the bottom face button, `b` the right, `x` the left, `y` the top
//! (SDL's SDL_GameControllerButton: "A: bottom face button", ...). What's
//! printed on them: an Xbox pad A at the bottom, B on the right, X on the
//! left, Y at the top; a Nintendo pad (the Switch Pro Controller) A on the
//! right, B at the bottom, Y on the left, X at the top; a PlayStation pad ✕
//! at the bottom, ○ on the right, □ on the left, △ at the top.

#[cfg(test)]
mod tests {
    use crate::host::controls::{
        Action, Controls, KEYBOARD, LABELS, Labels, REMOTE_OK, SYSTEMS, Scope, System,
    };

    const XBOX: &str = "Xbox Wireless Controller";
    const SWITCH: &str = "Nintendo Switch Pro Controller";
    const DUALSENSE: &str = "PS5 Controller";
    const NES: Scope = Scope::System(System::Nes);
    const X16: Scope = Scope::System(System::X16);

    #[test]
    fn what_is_printed_is_by_the_pads_maker() {
        assert_eq!(Labels::of_name(XBOX), Labels::Xbox);
        assert_eq!(Labels::of_name(SWITCH), Labels::Nintendo);
        assert_eq!(Labels::of_name(DUALSENSE), Labels::PlayStation);
        let faces = |labels: Labels| ["a", "b", "x", "y"].map(|button| labels.say(button));
        assert_eq!(faces(Labels::Xbox), ["A", "B", "X", "Y"]);
        assert_eq!(faces(Labels::Nintendo), ["B", "A", "Y", "X"]);
        assert_eq!(faces(Labels::PlayStation), ["✕", "○", "□", "△"]);
        assert_eq!(Labels::Nintendo.say("lefttrigger"), "ZL");
        assert_eq!(Labels::PlayStation.say("rightshoulder"), "R1");
        assert_eq!(Labels::Xbox.say("dpup"), "D-pad up");
    }

    #[test]
    fn a_consoles_a_and_b_are_where_its_own_pad_has_them_on_every_pad() {
        let controls = Controls::default();
        for pad in [XBOX, SWITCH, DUALSENSE, "Some Other Pad"] {
            // A on the right, B at the bottom, as a SNES pad has them.
            assert_eq!(controls.of(pad, NES, Action::A), ["b"], "{pad}");
            assert_eq!(controls.of(pad, NES, Action::B), ["a"], "{pad}");
            let x16 = [Action::A, Action::B, Action::X, Action::Y]
                .map(|action| controls.of(pad, X16, action));
            assert_eq!(x16, [["b"], ["a"], ["y"], ["x"]], "{pad}");
        }
    }

    #[test]
    fn the_menus_choose_with_the_button_printed_a_and_go_back_with_b() {
        let controls = Controls::default();
        let menus = |pad| {
            let labels = controls.labels(pad);
            [Action::MenuAccept, Action::MenuBack]
                .map(|action| labels.say(&controls.of(pad, Scope::App, action)[0]))
        };
        assert_eq!(menus(XBOX), ["A", "B"]);
        assert_eq!(menus(SWITCH), ["A", "B"]);
        assert_eq!(menus(DUALSENSE), ["✕", "○"]);
    }

    #[test]
    fn the_keyboard_has_its_keys_for_a_console_and_none_for_an_apples_buttons() {
        let controls = Controls::default();
        assert_eq!(controls.of(KEYBOARD, NES, Action::A), ["X"]);
        assert_eq!(
            controls.of(KEYBOARD, NES, Action::Select),
            ["Right Shift", "Tab"]
        );
        assert_eq!(controls.of(KEYBOARD, Scope::App, Action::Library), ["F5"]);
        let apple = Scope::System(System::Apple2);
        assert!(controls.mapping(KEYBOARD, apple).is_empty());
    }

    #[test]
    fn a_change_is_that_controllers_and_that_systems_alone() {
        let mut controls = Controls::default();
        controls.bind(XBOX, NES, Action::A, "x");
        assert_eq!(controls.of(XBOX, NES, Action::A), ["x"]);
        assert_eq!(controls.of(SWITCH, NES, Action::A), ["b"], "another pad's");
        assert_eq!(controls.of(XBOX, X16, Action::A), ["b"], "another system's");
        assert_eq!(
            controls.of(KEYBOARD, NES, Action::A),
            ["X"],
            "the keyboard's"
        );
        assert_eq!(controls.of(XBOX, NES, Action::B), ["a"], "the rest of it");
    }

    #[test]
    fn a_button_bound_again_leaves_what_it_was_for() {
        let mut controls = Controls::default();
        controls.bind(XBOX, NES, Action::A, "a");
        assert_eq!(controls.of(XBOX, NES, Action::A), ["a"]);
        assert!(controls.of(XBOX, NES, Action::B).is_empty(), "B had it");
        controls.unbind(XBOX, NES, Action::A);
        assert!(controls.of(XBOX, NES, Action::A).is_empty());
    }

    #[test]
    fn a_pads_left_stick_steers_whatever_its_d_pad_is_bound_to() {
        let mut controls = Controls::default();
        controls.bind(XBOX, NES, Action::Up, "y");
        let pushed = |button: &str| button == "lefty-";
        assert!(controls.holds(XBOX, NES, Action::Up, pushed));
        assert!(!controls.holds(XBOX, NES, Action::Down, pushed));
        assert!(
            !controls.holds(KEYBOARD, NES, Action::Up, pushed),
            "no keyboard's stick"
        );
        assert!(!controls.holds(XBOX, Scope::App, Action::MenuAccept, pushed));
    }

    #[test]
    fn a_pads_labels_can_be_chosen_over_what_its_name_says() {
        let mut controls = Controls::default();
        // An 8BitDo pad passing as an Xbox pad, its buttons printed as
        // Nintendo's.
        let pad = "Xbox 360 Controller";
        controls.set_labels(pad, Labels::Nintendo);
        assert_eq!(controls.labels(pad).say("b"), "A");
        assert_eq!(controls.of(pad, Scope::App, Action::MenuAccept), ["b"]);
        assert_eq!(
            controls.of(pad, NES, Action::A),
            ["b"],
            "a console's by where"
        );
    }

    #[test]
    fn what_is_kept_is_what_comes_back() {
        let odd = "Pad [Two] \"B\"";
        let mut controls = Controls::default();
        controls.bind(XBOX, NES, Action::A, "x");
        controls.bind(KEYBOARD, NES, Action::B, "Left Shift");
        controls.unbind(odd, X16, Action::L);
        controls.set_labels("8BitDo SN30 Pro", Labels::Nintendo);
        controls.unbind(SWITCH, Scope::App, Action::Library);
        let kept = Controls::parse(&controls.text());
        assert_eq!(kept, controls);
    }

    #[test]
    fn everything_unbound_is_kept_as_nothing_not_the_defaults() {
        let mut controls = Controls::default();
        for &action in System::Nes.actions() {
            controls.unbind(XBOX, NES, action);
        }
        let kept = Controls::parse(&controls.text());
        assert!(kept.mapping(XBOX, NES).is_empty());
    }

    #[test]
    fn a_line_it_doesnt_know_is_left_out_and_the_rest_kept() {
        let kept = Controls::parse(
            "[Xbox Wireless Controller]\nlabels sega\nnes a x\nnes jump y\nsnes a b\nnes l y\n",
        );
        assert_eq!(kept.of(XBOX, NES, Action::A), ["x"]);
        assert!(
            kept.of(XBOX, NES, Action::B).is_empty(),
            "the NES's kept, those alone"
        );
        assert_eq!(kept.labels(XBOX), Labels::Xbox);
    }

    #[test]
    fn a_file_of_the_old_players_bindings_is_the_defaults() {
        let kept = Controls::parse("1 a key:C\n2 a pad:b\n1 menu-accept pad:a\n");
        assert_eq!(kept, Controls::default());
    }

    #[test]
    fn a_controller_can_be_put_back_one_system_at_a_time() {
        let mut controls = Controls::default();
        controls.bind(XBOX, NES, Action::A, "x");
        controls.bind(XBOX, X16, Action::A, "x");
        controls.reset(XBOX, NES);
        assert_eq!(controls.of(XBOX, NES, Action::A), ["b"]);
        assert_eq!(controls.of(XBOX, X16, Action::A), ["x"]);
    }

    #[test]
    fn a_tv_remotes_ok_is_never_bound() {
        let mut controls = Controls::default();
        controls.bind(KEYBOARD, NES, Action::A, REMOTE_OK);
        controls.bind(KEYBOARD, Scope::App, Action::MenuAccept, REMOTE_OK);
        assert_eq!(controls, Controls::default());
    }

    #[test]
    fn every_systems_every_action_has_a_pads_button() {
        let controls = Controls::default();
        for system in SYSTEMS {
            for &action in system.actions() {
                assert!(
                    !controls.of(XBOX, Scope::System(system), action).is_empty(),
                    "{system:?} {action:?}"
                );
            }
        }
        assert_eq!(LABELS.len(), 3);
    }
}
