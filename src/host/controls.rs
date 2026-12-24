//! What's pressed for what: each controller its own, the keyboard and each
//! gamepad by its name, and each of those for each system, and for the app
//! (its menus, the way back to the library, fast-forward and rewind). What's
//! changed of one is that one's alone.
//!
//! A gamepad's buttons are named as SDL names them by where they are (its
//! labels off): `a` the bottom face button, `b` the right, `x` the left,
//! `y` the top; `back`, `start`, `guide`, the shoulders, the sticks pressed
//! and the D-pad (`dpup`); and a stick or trigger pushed well over,
//! `lefttrigger` or `rightx-`. What's shown of one is what's printed on it,
//! by its maker (`Labels`): a Nintendo pad's `b`, on the right, is its A. A
//! key's named as the window names it, `X` or `Right Shift`. Its left stick
//! always steers as its D-pad does, bound or not.
//!
//! The defaults are by where the buttons are, as the console's own pad has
//! them, the same on every pad: a console's A on the right, its B at the
//! bottom, its X at the top and its Y on the left; and the menus choosing
//! with the button printed A (✕ on a PlayStation pad's), going back with
//! the one printed B (○).
//!
//! Kept in a file of a section a controller, its name in brackets, then its
//! labels, if they're chosen, and a binding a line: the system (or `app`),
//! the action, the button or key. A controller and system with nothing kept
//! has the defaults; one with any binding kept has those alone. The
//! function keys aren't here: they're always what they are, so that nothing
//! can be lost.

use crate::host::files;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    Select,
    Start,
    TurboA,
    TurboB,
    X,
    Y,
    L,
    R,
    Library,
    FastForward,
    Rewind,
    MenuAccept,
    MenuBack,
}

pub const ACTIONS: [Action; 19] = [
    Action::Up,
    Action::Down,
    Action::Left,
    Action::Right,
    Action::A,
    Action::B,
    Action::Select,
    Action::Start,
    Action::TurboA,
    Action::TurboB,
    Action::X,
    Action::Y,
    Action::L,
    Action::R,
    Action::Library,
    Action::FastForward,
    Action::Rewind,
    Action::MenuAccept,
    Action::MenuBack,
];

/// The file's word for an action.
pub fn word(action: Action) -> &'static str {
    match action {
        Action::Up => "up",
        Action::Down => "down",
        Action::Left => "left",
        Action::Right => "right",
        Action::A => "a",
        Action::B => "b",
        Action::Select => "select",
        Action::Start => "start",
        Action::TurboA => "turbo-a",
        Action::TurboB => "turbo-b",
        Action::X => "x",
        Action::Y => "y",
        Action::L => "l",
        Action::R => "r",
        Action::Library => "library",
        Action::FastForward => "fast",
        Action::Rewind => "rewind",
        Action::MenuAccept => "menu-accept",
        Action::MenuBack => "menu-back",
    }
}

/// The systems a controller has a mapping for each of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum System {
    #[default]
    Nes,
    Atari2600,
    Atari7800,
    X16,
    Apple2,
}

pub const SYSTEMS: [System; 5] = [
    System::Nes,
    System::Atari2600,
    System::Atari7800,
    System::X16,
    System::Apple2,
];

impl System {
    /// The file's word for it, as the library names its shelf.
    pub fn word(self) -> &'static str {
        match self {
            System::Nes => "nes",
            System::Atari2600 => "atari2600",
            System::Atari7800 => "atari7800",
            System::X16 => "x16",
            System::Apple2 => "apple2",
        }
    }

    pub fn parse(word: &str) -> Option<System> {
        SYSTEMS.into_iter().find(|system| system.word() == word)
    }

    /// Its name on the screen.
    pub fn title(self) -> &'static str {
        match self {
            System::Nes => "NES",
            System::Atari2600 => "Atari 2600",
            System::Atari7800 => "Atari 7800",
            System::X16 => "Commander X16",
            System::Apple2 => "Apple II",
        }
    }

    /// What its controller has: an Apple's joystick its stick and two
    /// buttons, the stick always the gamepad's.
    pub fn actions(self) -> &'static [Action] {
        use Action::*;
        match self {
            System::Nes => &[Up, Down, Left, Right, A, B, Select, Start, TurboA, TurboB],
            System::Atari2600 => &[Up, Down, Left, Right, A, Select, Start],
            System::Atari7800 => &[Up, Down, Left, Right, A, B, Select, Start],
            System::X16 => &[Up, Down, Left, Right, A, B, X, Y, L, R, Select, Start],
            System::Apple2 => &[A, B],
        }
    }

    /// An action's name, as its console calls it: the 2600's one button
    /// Fire; Select and Start its console's switches, the Ataris'.
    pub fn name(self, action: Action) -> &'static str {
        match (self, action) {
            (System::Atari2600, Action::A) => "Fire",
            (System::Atari2600 | System::Atari7800, Action::Select) => "Select switch",
            (System::Atari2600 | System::Atari7800, Action::Start) => "Reset switch",
            (System::Atari7800, Action::A) => "Button 1",
            (System::Atari7800, Action::B) => "Button 2",
            (System::Apple2, Action::A) => "Button 0",
            (System::Apple2, Action::B) => "Button 1",
            _ => action_name(action),
        }
    }
}

/// An action's name on the screen, as a console's pad has it.
pub fn action_name(action: Action) -> &'static str {
    match action {
        Action::Up => "Up",
        Action::Down => "Down",
        Action::Left => "Left",
        Action::Right => "Right",
        Action::A => "A",
        Action::B => "B",
        Action::Select => "Select",
        Action::Start => "Start",
        Action::TurboA => "Turbo A",
        Action::TurboB => "Turbo B",
        Action::X => "X",
        Action::Y => "Y",
        Action::L => "L",
        Action::R => "R",
        Action::Library => "Back to the library",
        Action::FastForward => "Fast forward",
        Action::Rewind => "Rewind",
        Action::MenuAccept => "Menus: choose",
        Action::MenuBack => "Menus: go back",
    }
}

/// What a mapping's for: the app's own, or a system's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    App,
    System(System),
}

/// The app's own: the menus, the way back, fast-forward and rewind.
pub const APP_ACTIONS: [Action; 5] = [
    Action::MenuAccept,
    Action::MenuBack,
    Action::Library,
    Action::FastForward,
    Action::Rewind,
];

impl Scope {
    pub fn word(self) -> &'static str {
        match self {
            Scope::App => "app",
            Scope::System(system) => system.word(),
        }
    }

    pub fn parse(word: &str) -> Option<Scope> {
        match word {
            "app" => Some(Scope::App),
            _ => System::parse(word).map(Scope::System),
        }
    }

    pub fn actions(self) -> &'static [Action] {
        match self {
            Scope::App => &APP_ACTIONS,
            Scope::System(system) => system.actions(),
        }
    }

    pub fn name(self, action: Action) -> &'static str {
        match self {
            Scope::App => action_name(action),
            Scope::System(system) => system.name(action),
        }
    }
}

/// The keyboard's name, as a controller: no gamepad's.
pub const KEYBOARD: &str = "Keyboard";

/// What's printed on a gamepad's buttons, by its maker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Labels {
    Xbox,
    PlayStation,
    Nintendo,
}

pub const LABELS: [Labels; 3] = [Labels::Xbox, Labels::PlayStation, Labels::Nintendo];

impl Labels {
    pub fn word(self) -> &'static str {
        match self {
            Labels::Xbox => "xbox",
            Labels::PlayStation => "playstation",
            Labels::Nintendo => "nintendo",
        }
    }

    pub fn parse(word: &str) -> Option<Labels> {
        LABELS.into_iter().find(|labels| labels.word() == word)
    }

    /// As a pad's name says: Sony's, Nintendo's, or, as most are labelled,
    /// an Xbox pad's.
    pub fn of_name(name: &str) -> Labels {
        let name = name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if has(&[
            "playstation",
            "sony",
            "dualshock",
            "dualsense",
            "ps3",
            "ps4",
            "ps5",
        ]) {
            Labels::PlayStation
        } else if has(&["nintendo", "switch", "pro controller", "joy-con"]) {
            Labels::Nintendo
        } else {
            Labels::Xbox
        }
    }

    /// The buttons printed A and B: the menus' choosing and going back.
    fn accept_and_back(self) -> (&'static str, &'static str) {
        match self {
            Labels::Nintendo => ("b", "a"),
            _ => ("a", "b"),
        }
    }

    /// A button, a stick or trigger pushed, as it's printed on the pad.
    pub fn say(self, button: &str) -> String {
        let pick =
            |xbox: &'static str, playstation: &'static str, nintendo: &'static str| match self {
                Labels::Xbox => xbox,
                Labels::PlayStation => playstation,
                Labels::Nintendo => nintendo,
            };
        let said = match button {
            "a" => pick("A", "✕", "B"),
            "b" => pick("B", "○", "A"),
            "x" => pick("X", "□", "Y"),
            "y" => pick("Y", "△", "X"),
            "back" => pick("View", "Share", "−"),
            "start" => pick("Menu", "Options", "+"),
            "guide" => pick("Xbox", "PS", "Home"),
            "leftshoulder" => pick("LB", "L1", "L"),
            "rightshoulder" => pick("RB", "R1", "R"),
            "lefttrigger" => pick("LT", "L2", "ZL"),
            "righttrigger" => pick("RT", "R2", "ZR"),
            "leftstick" => pick("LS", "L3", "Left stick press"),
            "rightstick" => pick("RS", "R3", "Right stick press"),
            "misc1" => pick("Share", "Mic", "Capture"),
            "touchpad" => "Touchpad",
            "dpup" => "D-pad up",
            "dpdown" => "D-pad down",
            "dpleft" => "D-pad left",
            "dpright" => "D-pad right",
            "leftx-" => "Left stick left",
            "leftx+" => "Left stick right",
            "lefty-" => "Left stick up",
            "lefty+" => "Left stick down",
            "rightx-" => "Right stick left",
            "rightx+" => "Right stick right",
            "righty-" => "Right stick up",
            "righty+" => "Right stick down",
            other => return other.to_string(),
        };
        said.to_string()
    }
}

/// What the left stick, pushed, steers: as its D-pad.
pub const STICK: [(Action, &str); 4] = [
    (Action::Up, "lefty-"),
    (Action::Down, "lefty+"),
    (Action::Left, "leftx-"),
    (Action::Right, "leftx+"),
];

/// A gamepad's, by default, for `scope`: by where the buttons are, the
/// same on every pad; the menus' by what's printed, `labels`.
fn pad_defaults(scope: Scope, labels: Labels) -> Vec<(Action, String)> {
    use Action::*;
    let directions = [
        (Up, "dpup"),
        (Down, "dpdown"),
        (Left, "dpleft"),
        (Right, "dpright"),
    ];
    let console = [(Select, "back"), (Start, "start")];
    let (accept, back) = labels.accept_and_back();
    let bindings: Vec<(Action, &str)> = match scope {
        Scope::App => vec![
            (MenuAccept, accept),
            (MenuBack, back),
            (Library, "guide"),
            (FastForward, "righttrigger"),
            (Rewind, "lefttrigger"),
        ],
        Scope::System(System::Nes) => [
            &directions[..],
            &[(A, "b"), (B, "a"), (TurboA, "y"), (TurboB, "x")],
            &console,
        ]
        .concat(),
        Scope::System(System::Atari2600) => {
            [&directions[..], &[(A, "b"), (A, "a")], &console].concat()
        }
        Scope::System(System::Atari7800) => {
            [&directions[..], &[(A, "b"), (B, "a")], &console].concat()
        }
        Scope::System(System::X16) => [
            &directions[..],
            &[
                (A, "b"),
                (B, "a"),
                (X, "y"),
                (Y, "x"),
                (L, "leftshoulder"),
                (R, "rightshoulder"),
            ],
            &console,
        ]
        .concat(),
        Scope::System(System::Apple2) => vec![(A, "a"), (B, "b")],
    };
    owned(bindings)
}

/// The keyboard's, by default, for `scope`. An Apple's joystick buttons are
/// the Alt keys and the keypad's 0 and ., always; the X16 takes its keys as
/// its own, as a computer's, but for what's bound here while it doesn't.
fn keyboard_defaults(scope: Scope) -> Vec<(Action, String)> {
    use Action::*;
    let directions = [(Up, "Up"), (Down, "Down"), (Left, "Left"), (Right, "Right")];
    let console = [(Select, "Right Shift"), (Select, "Tab"), (Start, "Return")];
    let bindings: Vec<(Action, &str)> = match scope {
        Scope::App => vec![(Library, "F5"), (FastForward, "`"), (Rewind, "Backspace")],
        Scope::System(System::Nes) => [
            &directions[..],
            &[(A, "X"), (B, "Z"), (TurboA, "S"), (TurboB, "A")],
            &console,
        ]
        .concat(),
        Scope::System(System::Atari2600) => {
            [&directions[..], &[(A, "X"), (A, "Z")], &console].concat()
        }
        Scope::System(System::Atari7800) => {
            [&directions[..], &[(A, "X"), (B, "Z")], &console].concat()
        }
        Scope::System(System::X16) => [
            &directions[..],
            &[(A, "X"), (B, "Z"), (X, "S"), (Y, "A")],
            &console,
        ]
        .concat(),
        Scope::System(System::Apple2) => Vec::new(),
    };
    owned(bindings)
}

fn owned(bindings: Vec<(Action, &str)>) -> Vec<(Action, String)> {
    bindings
        .into_iter()
        .map(|(action, source)| (action, source.to_string()))
        .collect()
}

/// A controller's, for one scope, as it's been changed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Mapping {
    controller: String,
    scope: Scope,
    bindings: Vec<(Action, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    /// Those changed from the defaults.
    mappings: Vec<Mapping>,
    /// Each controller's labels, where they're chosen, not as its name says.
    labels: Vec<(String, Labels)>,
}

impl Controls {
    /// What's printed on `controller`'s buttons: as chosen, or as its name
    /// says.
    pub fn labels(&self, controller: &str) -> Labels {
        self.labels
            .iter()
            .find(|(name, _)| name == controller)
            .map_or_else(|| Labels::of_name(controller), |&(_, labels)| labels)
    }

    /// `controller`'s labels chosen.
    pub fn set_labels(&mut self, controller: &str, labels: Labels) {
        self.labels.retain(|(name, _)| name != controller);
        self.labels.push((controller.to_string(), labels));
    }

    /// The defaults of `controller`, for `scope`.
    fn defaults(&self, controller: &str, scope: Scope) -> Vec<(Action, String)> {
        if controller == KEYBOARD {
            keyboard_defaults(scope)
        } else {
            pad_defaults(scope, self.labels(controller))
        }
    }

    /// All `controller` has for `scope`: as changed, or the defaults.
    pub fn mapping(&self, controller: &str, scope: Scope) -> Vec<(Action, String)> {
        self.mappings
            .iter()
            .find(|mapping| mapping.controller == controller && mapping.scope == scope)
            .map_or_else(
                || self.defaults(controller, scope),
                |mapping| mapping.bindings.clone(),
            )
    }

    /// What's bound to `action`, of `controller`'s for `scope`.
    pub fn of(&self, controller: &str, scope: Scope, action: Action) -> Vec<String> {
        self.mapping(controller, scope)
            .into_iter()
            .filter(|(what, _)| *what == action)
            .map(|(_, source)| source)
            .collect()
    }

    /// Whether `action`'s held on `controller`, by what `held` says of each
    /// of its buttons or keys.
    pub fn holds(
        &self,
        controller: &str,
        scope: Scope,
        action: Action,
        held: impl Fn(&str) -> bool,
    ) -> bool {
        let mapped = self
            .mapping(controller, scope)
            .iter()
            .any(|(what, source)| *what == action && held(source));
        let steered = controller != KEYBOARD
            && matches!(scope, Scope::System(_))
            && STICK
                .iter()
                .any(|&(what, stick)| what == action && held(stick));
        mapped || steered
    }

    /// `source` bound to `action`, of `controller`'s for `scope`: in place
    /// of what was, and no longer anything else there. A TV remote's OK
    /// isn't bound.
    pub fn bind(&mut self, controller: &str, scope: Scope, action: Action, source: &str) {
        if controller == KEYBOARD && source == REMOTE_OK {
            return;
        }
        let mut bindings = self.mapping(controller, scope);
        bindings.retain(|(what, old)| *what != action && old != source);
        bindings.push((action, source.to_string()));
        self.keep(controller, scope, bindings);
    }

    /// Nothing bound to `action`, of `controller`'s for `scope`.
    pub fn unbind(&mut self, controller: &str, scope: Scope, action: Action) {
        let mut bindings = self.mapping(controller, scope);
        bindings.retain(|(what, _)| *what != action);
        self.keep(controller, scope, bindings);
    }

    fn keep(&mut self, controller: &str, scope: Scope, bindings: Vec<(Action, String)>) {
        self.reset(controller, scope);
        self.mappings.push(Mapping {
            controller: controller.to_string(),
            scope,
            bindings,
        });
    }

    /// `controller`'s for `scope` put back as they were.
    pub fn reset(&mut self, controller: &str, scope: Scope) {
        self.mappings
            .retain(|mapping| mapping.controller != controller || mapping.scope != scope);
    }

    /// As it's kept: a section a controller.
    pub fn text(&self) -> String {
        let mut controllers: Vec<&str> = self
            .labels
            .iter()
            .map(|(name, _)| name.as_str())
            .chain(
                self.mappings
                    .iter()
                    .map(|mapping| mapping.controller.as_str()),
            )
            .collect();
        controllers.dedup();
        let mut seen = Vec::new();
        let mut text = String::new();
        for controller in controllers {
            if seen.contains(&controller) {
                continue;
            }
            seen.push(controller);
            text += &format!("[{controller}]\n");
            if let Some((_, labels)) = self.labels.iter().find(|(name, _)| name == controller) {
                text += &format!("labels {}\n", labels.word());
            }
            for mapping in self.mappings.iter().filter(|m| m.controller == controller) {
                if mapping.bindings.is_empty() {
                    text += &format!("{} none\n", mapping.scope.word());
                }
                for (action, source) in &mapping.bindings {
                    let scope = mapping.scope.word();
                    text += &format!("{scope} {} {source}\n", word(*action));
                }
            }
        }
        text
    }

    /// As `text` has it; any line it doesn't know left out.
    pub fn parse(text: &str) -> Controls {
        let mut controls = Controls::default();
        let mut controller: Option<String> = None;
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if let Some(name) = line
                .strip_prefix('[')
                .and_then(|line| line.strip_suffix(']'))
            {
                controller = Some(name.to_string());
                continue;
            }
            let Some(controller) = &controller else {
                continue;
            };
            let mut parts = line.splitn(3, ' ');
            let (Some(first), Some(second)) = (parts.next(), parts.next()) else {
                continue;
            };
            if first == "labels" {
                if let Some(labels) = Labels::parse(second) {
                    controls.set_labels(controller, labels);
                }
                continue;
            }
            let Some(scope) = Scope::parse(first) else {
                continue;
            };
            let found = controls
                .mappings
                .iter_mut()
                .find(|mapping| &mapping.controller == controller && mapping.scope == scope);
            let mapping = match found {
                Some(mapping) => mapping,
                None => {
                    controls.mappings.push(Mapping {
                        controller: controller.clone(),
                        scope,
                        bindings: Vec::new(),
                    });
                    controls.mappings.last_mut().expect("just pushed")
                }
            };
            let action = ACTIONS.into_iter().find(|&action| word(action) == second);
            if let (Some(action), Some(source)) = (action, parts.next())
                && scope.actions().contains(&action)
            {
                mapping.bindings.push((action, source.to_string()));
            }
        }
        controls
    }

    /// What's kept, or the defaults.
    pub fn load() -> Controls {
        files::read(&path()).map_or_else(
            |_| Controls::default(),
            |text| Controls::parse(&String::from_utf8_lossy(&text)),
        )
    }

    pub fn save(&self) -> std::io::Result<()> {
        save_text(&self.text())
    }
}

/// `text` kept as the controls, as `Controls::text` has them.
pub fn save_text(text: &str) -> std::io::Result<()> {
    let path = path();
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    files::save(&path, text.as_bytes())
}

/// Where they're kept: the system's place for a program's settings.
pub fn path() -> PathBuf {
    let home = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let folder = if cfg!(windows) {
        home("APPDATA").map(|data| data.join("Open Bus"))
    } else if cfg!(target_os = "macos") {
        home("HOME").map(|home| home.join("Library/Application Support/Open Bus"))
    } else {
        home("XDG_CONFIG_HOME")
            .or_else(|| home("HOME").map(|home| home.join(".config")))
            .map(|config| config.join("open-bus"))
    };
    folder.unwrap_or_default().join("controllers.txt")
}

/// A TV remote's OK, the middle of its arrows, as Android gives it: the key
/// Select, which a computer's keyboard hasn't. Not a control: never bound,
/// nor kept. It chooses in the menus, always (and in a game is nothing).
pub const REMOTE_OK: &str = "Select";
