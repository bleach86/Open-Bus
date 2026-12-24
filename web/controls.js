// What's pressed for what, on the page: as host/controls.rs has it for the
// emulator, the same rules, the same defaults and the same text kept, so
// that the app's page and the emulator are of one mind. Each controller has
// its own, the keyboard and each gamepad by its name, for each system and
// for the app (its menus, the way back to the library, fast-forward and
// rewind).
//
// A gamepad's buttons are named as the emulator's SDL names them by where
// they are: `a` the bottom face button, `b` the right, `x` the left, `y` the
// top; `back`, `start`, `guide`, the shoulders, the sticks pressed and the
// D-pad (`dpup`); a stick or trigger pushed well over, `lefttrigger` or
// `rightx-`. What's shown of one is what's printed on it, by its maker. A
// key's named as SDL names it, `X` or `Right Shift`. A pad's left stick
// always steers as its D-pad does.
//
// The defaults are by where the buttons are, as the console's own pad has
// them, the same on every pad: a console's A on the right, its B at the
// bottom, its X at the top and its Y on the left; the menus choosing with
// the button printed A (✕) and going back with the one printed B (○).

export const KEYBOARD = 'Keyboard';
/// Each player's: four, as a NES's Four Score has them.
export const PLAYERS = 4;
export const APP = 'app';

/// Each system's controller: what it has, the file's words, and its name.
export const SYSTEMS = {
    nes: {
        title: 'NES',
        actions: ['up', 'down', 'left', 'right', 'a', 'b', 'select', 'start', 'turbo-a', 'turbo-b'],
    },
    atari2600: { title: 'Atari 2600', actions: ['up', 'down', 'left', 'right', 'a', 'select', 'start'] },
    atari7800: { title: 'Atari 7800', actions: ['up', 'down', 'left', 'right', 'a', 'b', 'select', 'start'] },
    x16: {
        title: 'Commander X16',
        actions: ['up', 'down', 'left', 'right', 'a', 'b', 'x', 'y', 'l', 'r', 'select', 'start'],
    },
    apple2: { title: 'Apple II', actions: ['a', 'b'] },
};
const APP_ACTIONS = ['menu-accept', 'menu-back', 'library', 'fast', 'rewind'];

/// What `scope`, a system's word or APP, has.
export const actionsOf = (scope) => (scope === APP ? APP_ACTIONS : SYSTEMS[scope].actions);

const NAMES = {
    up: 'Up',
    down: 'Down',
    left: 'Left',
    right: 'Right',
    a: 'A',
    b: 'B',
    select: 'Select',
    start: 'Start',
    'turbo-a': 'Turbo A',
    'turbo-b': 'Turbo B',
    x: 'X',
    y: 'Y',
    l: 'L',
    r: 'R',
    library: 'Back to the library',
    fast: 'Fast forward',
    rewind: 'Rewind',
    'menu-accept': 'Menus: choose',
    'menu-back': 'Menus: go back',
};

/// An action's name, as `scope`'s console calls it.
export function actionName(scope, action) {
    const own = {
        atari2600: { a: 'Fire', select: 'Select switch', start: 'Reset switch' },
        atari7800: { a: 'Button 1', b: 'Button 2', select: 'Select switch', start: 'Reset switch' },
        apple2: { a: 'Button 0', b: 'Button 1' },
    }[scope];
    return own?.[action] ?? NAMES[action];
}

export const LABELS = ['xbox', 'playstation', 'nintendo'];
export const LABELS_NAMED = { xbox: 'Xbox', playstation: 'PlayStation', nintendo: 'Nintendo' };

/// What's printed on a pad's buttons, as its name says.
export function labelsOfName(name) {
    if (/playstation|sony|dualshock|dualsense|ps3|ps4|ps5/i.test(name)) {
        return 'playstation';
    }
    return /nintendo|switch|pro controller|joy-con/i.test(name) ? 'nintendo' : 'xbox';
}

const PRINTED = {
    a: ['A', '✕', 'B'],
    b: ['B', '○', 'A'],
    x: ['X', '□', 'Y'],
    y: ['Y', '△', 'X'],
    back: ['View', 'Share', '−'],
    start: ['Menu', 'Options', '+'],
    guide: ['Xbox', 'PS', 'Home'],
    leftshoulder: ['LB', 'L1', 'L'],
    rightshoulder: ['RB', 'R1', 'R'],
    lefttrigger: ['LT', 'L2', 'ZL'],
    righttrigger: ['RT', 'R2', 'ZR'],
    leftstick: ['LS', 'L3', 'Left stick press'],
    rightstick: ['RS', 'R3', 'Right stick press'],
    misc1: ['Share', 'Mic', 'Capture'],
};
const PLACES = {
    touchpad: 'Touchpad',
    dpup: 'D-pad up',
    dpdown: 'D-pad down',
    dpleft: 'D-pad left',
    dpright: 'D-pad right',
    'leftx-': 'Left stick left',
    'leftx+': 'Left stick right',
    'lefty-': 'Left stick up',
    'lefty+': 'Left stick down',
    'rightx-': 'Right stick left',
    'rightx+': 'Right stick right',
    'righty-': 'Right stick up',
    'righty+': 'Right stick down',
};

/// A button, a stick or trigger pushed, as it's printed on a pad of
/// `labels`.
export const say = (labels, button) =>
    PRINTED[button]?.[LABELS.indexOf(labels)] ?? PLACES[button] ?? button;

/// What the left stick, pushed, steers: as its D-pad.
const STICK = { up: 'lefty-', down: 'lefty+', left: 'leftx-', right: 'leftx+' };

function padDefaults(scope, labels) {
    const directions = [
        ['up', 'dpup'],
        ['down', 'dpdown'],
        ['left', 'dpleft'],
        ['right', 'dpright'],
    ];
    const console = [
        ['select', 'back'],
        ['start', 'start'],
    ];
    const [accept, back] = labels === 'nintendo' ? ['b', 'a'] : ['a', 'b'];
    const own = {
        app: [
            ['menu-accept', accept],
            ['menu-back', back],
            ['library', 'guide'],
            ['fast', 'righttrigger'],
            ['rewind', 'lefttrigger'],
        ],
        nes: [...directions, ['a', 'b'], ['b', 'a'], ['turbo-a', 'y'], ['turbo-b', 'x'], ...console],
        atari2600: [...directions, ['a', 'b'], ['a', 'a'], ...console],
        atari7800: [...directions, ['a', 'b'], ['b', 'a'], ...console],
        x16: [
            ...directions,
            ['a', 'b'],
            ['b', 'a'],
            ['x', 'y'],
            ['y', 'x'],
            ['l', 'leftshoulder'],
            ['r', 'rightshoulder'],
            ...console,
        ],
        apple2: [
            ['a', 'a'],
            ['b', 'b'],
        ],
    };
    return own[scope];
}

function keyboardDefaults(scope) {
    const directions = [
        ['up', 'Up'],
        ['down', 'Down'],
        ['left', 'Left'],
        ['right', 'Right'],
    ];
    const console = [
        ['select', 'Right Shift'],
        ['select', 'Tab'],
        ['start', 'Return'],
    ];
    const own = {
        app: [
            ['library', 'F5'],
            ['fast', '`'],
            ['rewind', 'Backspace'],
        ],
        nes: [...directions, ['a', 'X'], ['b', 'Z'], ['turbo-a', 'S'], ['turbo-b', 'A'], ...console],
        atari2600: [...directions, ['a', 'X'], ['a', 'Z'], ...console],
        atari7800: [...directions, ['a', 'X'], ['b', 'Z'], ...console],
        x16: [...directions, ['a', 'X'], ['b', 'Z'], ['x', 'S'], ['y', 'A'], ...console],
        apple2: [],
    };
    return own[scope];
}

const isScope = (word) => word === APP || word in SYSTEMS;

/// Every controller's, as the emulator keeps them: those changed from the
/// defaults, and the labels chosen.
export class Controls {
    constructor(text = '') {
        /// `${controller}\n${scope}` to its bindings, [action, button] each.
        this.mappings = new Map();
        this.chosenLabels = new Map();
        let controller = null;
        for (const line of text.split('\n').map((line) => line.replace(/\r$/, ''))) {
            const section = /^\[(.*)\]$/.exec(line);
            if (section) {
                controller = section[1];
                continue;
            }
            if (controller === null) {
                continue;
            }
            const [first, second, ...rest] = line.split(' ');
            if (first === 'labels') {
                if (LABELS.includes(second)) {
                    this.chosenLabels.set(controller, second);
                }
                continue;
            }
            if (!isScope(first) || second === undefined) {
                continue;
            }
            const key = `${controller}\n${first}`;
            if (!this.mappings.has(key)) {
                this.mappings.set(key, []);
            }
            if (rest.length && actionsOf(first).includes(second)) {
                this.mappings.get(key).push([second, rest.join(' ')]);
            }
        }
    }

    /// What's printed on `controller`'s buttons: as chosen, or as its name
    /// says.
    labels(controller) {
        return this.chosenLabels.get(controller) ?? labelsOfName(controller);
    }

    setLabels(controller, labels) {
        this.chosenLabels.set(controller, labels);
    }

    /// All `controller` has for `scope`: as changed, or the defaults.
    mapping(controller, scope) {
        const changed = this.mappings.get(`${controller}\n${scope}`);
        if (changed) {
            return changed.map((binding) => [...binding]);
        }
        return controller === KEYBOARD ? keyboardDefaults(scope) : padDefaults(scope, this.labels(controller));
    }

    /// What's bound to `action`, of `controller`'s for `scope`.
    of(controller, scope, action) {
        return this.mapping(controller, scope)
            .filter(([what]) => what === action)
            .map(([, button]) => button);
    }

    /// Whether `action`'s held on `controller`, by what `held` says of each
    /// of its buttons or keys.
    holds(controller, scope, action, held) {
        const mapped = this.mapping(controller, scope).some(([what, button]) => what === action && held(button));
        const steered = controller !== KEYBOARD && scope !== APP && STICK[action] && held(STICK[action]);
        return mapped || Boolean(steered);
    }

    /// `button` bound to `action`, of `controller`'s for `scope`: in place of
    /// what was, and no longer anything else there.
    bind(controller, scope, action, button) {
        const bindings = this.mapping(controller, scope).filter(([what, old]) => what !== action && old !== button);
        this.mappings.set(`${controller}\n${scope}`, [...bindings, [action, button]]);
    }

    unbind(controller, scope, action) {
        const bindings = this.mapping(controller, scope).filter(([what]) => what !== action);
        this.mappings.set(`${controller}\n${scope}`, bindings);
    }

    /// `controller`'s for `scope` put back as they were.
    reset(controller, scope) {
        this.mappings.delete(`${controller}\n${scope}`);
    }

    /// As it's kept: a section a controller.
    text() {
        const controllers = [
            ...new Set([...this.chosenLabels.keys(), ...[...this.mappings.keys()].map((key) => key.split('\n')[0])]),
        ];
        return controllers
            .map((controller) => {
                const lines = [`[${controller}]`];
                if (this.chosenLabels.has(controller)) {
                    lines.push(`labels ${this.chosenLabels.get(controller)}`);
                }
                for (const [key, bindings] of this.mappings) {
                    const [whose, scope] = key.split('\n');
                    if (whose !== controller) {
                        continue;
                    }
                    if (!bindings.length) {
                        lines.push(`${scope} none`);
                    }
                    lines.push(...bindings.map(([action, button]) => `${scope} ${action} ${button}`));
                }
                return lines.map((line) => `${line}\n`).join('');
            })
            .join('');
    }
}

/// A gamepad's name, as the emulator's SDL has it: the browser's id without
/// what the browser adds of its own, Chrome's "(STANDARD GAMEPAD Vendor:
/// 045e Product: 0b13)" after it, Firefox's "045e-0b13-" before it.
export const padName = (pad) =>
    pad.id
        .replace(/\s*\((STANDARD GAMEPAD\s*)?Vendor: \w+ Product: \w+\)\s*$/i, '')
        .replace(/\s*\(STANDARD GAMEPAD\)\s*$/i, '')
        .replace(/^[0-9a-f]{1,4}-[0-9a-f]{1,4}-/i, '')
        .trim();

/// The standard layout's buttons, as the emulator names them.
const STANDARD = [
    'a',
    'b',
    'x',
    'y',
    'leftshoulder',
    'rightshoulder',
    'lefttrigger',
    'righttrigger',
    'back',
    'start',
    'leftstick',
    'rightstick',
    'dpup',
    'dpdown',
    'dpleft',
    'dpright',
    'guide',
];

/// How far a stick or trigger's pushed to be held, and taken as centred.
const PUSHED = 0.5;
const DEAD_ZONE = 0.15;

/// What a gamepad holds, as the emulator names its buttons, and its left
/// stick. A pad the browser has no layout for comes as it is: an Xbox pad on
/// Linux in Chrome is that, Back and Start 6 and 7, its D-pad two axes, its
/// triggers axes 2 and 5. Firefox on Linux goes by the kernel's button
/// names, and an Xbox pad's X is sent as BTN_NORTH.
export function padHeld(pad) {
    const held = new Set();
    if (!pad) {
        return { held, stick: [0, 0] };
    }
    const axis = (n) => {
        const travel = pad.axes[n] ?? 0;
        return Math.abs(travel) < DEAD_ZONE ? 0 : travel;
    };
    const raw = pad.mapping === '' && pad.buttons.length === 11 && pad.axes.length === 8;
    const swapped = /Linux.*Firefox/.test(globalThis.navigator?.userAgent ?? '') && /x-?box/i.test(pad.id);
    const names = raw
        ? ['a', 'b', 'x', 'y', 'leftshoulder', 'rightshoulder', 'back', 'start', 'guide', 'leftstick', 'rightstick']
        : swapped
          ? ['a', 'b', 'y', 'x', ...STANDARD.slice(4)]
          : STANDARD;
    pad.buttons.forEach((button, n) => {
        if (button?.pressed && names[n]) {
            held.add(names[n]);
        }
    });
    if (raw) {
        const ways = [
            [7, -1, 'dpup'],
            [7, 1, 'dpdown'],
            [6, -1, 'dpleft'],
            [6, 1, 'dpright'],
        ];
        for (const [n, way, name] of ways) {
            if (axis(n) * way > PUSHED) {
                held.add(name);
            }
        }
        for (const [n, name] of [
            [2, 'lefttrigger'],
            [5, 'righttrigger'],
        ]) {
            if (axis(n) > PUSHED) {
                held.add(name);
            }
        }
    }
    const sticks = raw ? [0, 1, 3, 4] : [0, 1, 2, 3];
    ['leftx', 'lefty', 'rightx', 'righty'].forEach((name, at) => {
        const travel = axis(sticks[at]);
        if (travel < -PUSHED) {
            held.add(`${name}-`);
        } else if (travel > PUSHED) {
            held.add(`${name}+`);
        }
    });
    return { held, stick: [axis(0), axis(1)] };
}

/// A key's name as the emulator's SDL has it, by the browser's code for it:
/// where it is, as the US layout has it.
export function keyName(code) {
    const found =
        /^Key([A-Z])$/.exec(code)?.[1] ??
        /^Digit(\d)$/.exec(code)?.[1] ??
        /^(F\d+)$/.exec(code)?.[1] ??
        (/^Numpad(\d)$/.exec(code) && `Keypad ${code.slice(-1)}`);
    if (found) {
        return found;
    }
    const named = {
        ArrowUp: 'Up',
        ArrowDown: 'Down',
        ArrowLeft: 'Left',
        ArrowRight: 'Right',
        Enter: 'Return',
        Escape: 'Escape',
        Backspace: 'Backspace',
        Tab: 'Tab',
        Space: 'Space',
        ShiftLeft: 'Left Shift',
        ShiftRight: 'Right Shift',
        ControlLeft: 'Left Ctrl',
        ControlRight: 'Right Ctrl',
        AltLeft: 'Left Alt',
        AltRight: 'Right Alt',
        MetaLeft: 'Left GUI',
        MetaRight: 'Right GUI',
        CapsLock: 'CapsLock',
        Backquote: '`',
        Minus: '-',
        Equal: '=',
        BracketLeft: '[',
        BracketRight: ']',
        Backslash: '\\',
        Semicolon: ';',
        Quote: "'",
        Comma: ',',
        Period: '.',
        Slash: '/',
        Insert: 'Insert',
        Delete: 'Delete',
        Home: 'Home',
        End: 'End',
        PageUp: 'PageUp',
        PageDown: 'PageDown',
        NumpadEnter: 'Keypad Enter',
        NumpadAdd: 'Keypad +',
        NumpadSubtract: 'Keypad -',
        NumpadMultiply: 'Keypad *',
        NumpadDivide: 'Keypad /',
        NumpadDecimal: 'Keypad .',
    };
    return named[code] ?? code;
}
