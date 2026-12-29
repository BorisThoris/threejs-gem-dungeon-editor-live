//! Keys as small numbers, so settings can be saved and the interface need not know what a keyboard is.

use gem_ui::{Bind, Tool};
use winit::keyboard::KeyCode::{self, *};

pub(crate) const VERSION: u8 = 8;

/// A key's code is its place here, plus one. Append only: saved settings refer to it.
const KEYS: &[(KeyCode, &str)] = &[
    (KeyA, "A"), (KeyB, "B"), (KeyC, "C"), (KeyD, "D"), (KeyE, "E"), (KeyF, "F"), (KeyG, "G"), (KeyH, "H"), (KeyI, "I"), (KeyJ, "J"), (KeyK, "K"), (KeyL, "L"), (KeyM, "M"),
    (KeyN, "N"), (KeyO, "O"), (KeyP, "P"), (KeyQ, "Q"), (KeyR, "R"), (KeyS, "S"), (KeyT, "T"), (KeyU, "U"), (KeyV, "V"), (KeyW, "W"), (KeyX, "X"), (KeyY, "Y"), (KeyZ, "Z"),
    (Digit0, "0"), (Digit1, "1"), (Digit2, "2"), (Digit3, "3"), (Digit4, "4"), (Digit5, "5"), (Digit6, "6"), (Digit7, "7"), (Digit8, "8"), (Digit9, "9"),
    (ShiftLeft, "Shift"), (ShiftRight, "R Shift"), (ControlLeft, "Ctrl"), (ControlRight, "R Ctrl"), (AltLeft, "Alt"), (AltRight, "R Alt"), (Space, "Space"), (Tab, "Tab"), (CapsLock, "Caps"),
    (ArrowUp, "Up"), (ArrowDown, "Down"), (ArrowLeft, "Left"), (ArrowRight, "Right"), (Comma, ","), (Period, "."), (Slash, "/"), (Semicolon, ";"), (Quote, "'"), (BracketLeft, "["), (BracketRight, "]"),
    (Minus, "-"), (Equal, "="), (Backquote, "~"), (Backslash, "\\"), (Backspace, "Back"), (Insert, "Ins"), (Delete, "Del"), (Home, "Home"), (End, "End"), (PageUp, "PgUp"), (PageDown, "PgDn"),
    (Numpad0, "Num 0"), (Numpad1, "Num 1"), (Numpad2, "Num 2"), (Numpad3, "Num 3"), (Numpad4, "Num 4"), (Numpad5, "Num 5"), (Numpad6, "Num 6"), (Numpad7, "Num 7"), (Numpad8, "Num 8"), (Numpad9, "Num 9"),
];

pub fn code(k: KeyCode) -> Option<u16> { KEYS.iter().position(|e| e.0 == k).map(|i| i as u16 + 1) }
/// And back.
#[cfg(test)]
pub fn key(code: u16) -> Option<KeyCode> { KEYS.get((code as usize).wrapping_sub(1)).map(|k| k.0) }
pub fn name(code: u16) -> String { KEYS.get((code as usize).wrapping_sub(1)).map_or("-", |k| k.1).into() }
pub fn digit(k: KeyCode) -> Option<u8> {
    [[Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9], [Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9]]
        .iter().find_map(|r| r.iter().position(|d| *d == k)).map(|d| d as u8).or(match k { Backspace => Some(10), Period | NumpadDecimal => Some(11), Semicolon => Some(12), _ => None })
}

fn default_for(b: Bind) -> u16 {
    code(match b {
        Bind::Up => KeyW, Bind::Down => KeyS, Bind::Left => KeyA, Bind::Right => KeyD, Bind::Sprint => ShiftLeft, Bind::Use => KeyE, Bind::Attack => KeyR, Bind::Kick => KeyF,
        Bind::Lamp => Backquote, Bind::Bar => KeyB, Bind::Mark => KeyJ, Bind::DropKey => KeyX, Bind::Inventory => KeyI, Bind::Slot1 => Digit4, Bind::Slot2 => Digit5, Bind::Slot3 => Digit6, Bind::Slot4 => Digit7, Bind::NextWeapon => KeyT, Bind::Power => KeyC, Bind::Heavy => KeyV, Bind::Quick => KeyZ, Bind::Offhand => KeyQ, Bind::Throw => KeyG, Bind::Jump => Space, Bind::Low => ControlLeft, Bind::Guard => KeyU, Bind::ThrowItem => KeyY,
        Bind::LeftWeapon => Digit1, Bind::BackWeapon => Digit2, Bind::RightWeapon => Digit3, Bind::Sheath => KeyH,
    }).unwrap_or(0)
}
/// A bind nobody has set (0) takes its default; or, if that key does something else by now, one that does nothing.
pub fn fill(keys: &mut [u16; Bind::ALL.len()]) {
    if keys[Bind::Throw as usize] == 0 && keys[Bind::Mark as usize] == default_for(Bind::Throw) {
        keys[Bind::Mark as usize] = 0;
    }
    if keys[Bind::Jump as usize] == 0 && keys[Bind::Attack as usize] == default_for(Bind::Jump) {
        keys[Bind::Attack as usize] = 0;
    }
    for i in 0..keys.len() {
        if keys[i] != 0 && keys[i] as usize <= KEYS.len() { continue; }
        let own = default_for(Bind::ALL[i]);
        let reserved = |k| Bind::ALL.iter().any(|b| default_for(*b) == k);
        keys[i] = if !keys.contains(&own) { own } else {
            (1..=KEYS.len() as u16).find(|k| !keys.contains(k) && !reserved(*k) && (Bind::ALL[i] != Bind::Kick || code(KeyK) != Some(*k))).unwrap_or(own)
        };
    }
}

/// What a player's key was, and what it is now, by the code of each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Moved { pub bind: Bind, pub old: u16, pub new: u16 }
impl Moved { pub fn says(self) -> String { format!("{} is now {}. It was {}.", self.bind.called(), name(self.new), name(self.old)) } }

/// Retire the old defaults together so that hand and movement keys can trade places. Says which keys somebody had are others once
/// the empty binds are filled.
pub fn moved(keys: &mut [u16; Bind::ALL.len()], version: u8) -> Vec<Moved> {
    if version >= VERSION { return vec![]; }
    let had = *keys;
    let old_throw = keys[Bind::Throw as usize];
    if version < 5 && old_throw != 0 && old_throw != default_for(Bind::Throw) && keys[Bind::ThrowItem as usize] == 0 {
        keys[Bind::ThrowItem as usize] = old_throw;
        keys[Bind::Throw as usize] = 0;
    }
    let is = |keys: &[u16], b: Bind, k| code(k) == Some(keys[b as usize]);
    if version < 3 {
        let old_kick = version == 0 && is(keys, Bind::Kick, KeyQ);
        let old_lamp = old_kick && is(keys, Bind::Lamp, KeyF);
        for (bind, old) in [(Bind::Attack, KeyT), (Bind::NextWeapon, KeyR),
            (Bind::Lamp, KeyQ), (Bind::Offhand, KeyF), (Bind::Low, KeyN)] {
            if is(keys, bind, old) { keys[bind as usize] = 0; }
        }
        if old_kick { keys[Bind::Kick as usize] = 0; }
        if old_lamp { keys[Bind::Lamp as usize] = 0; }
    }
    for (bind, old) in [(Bind::Lamp, KeyL), (Bind::Mark, KeyH), (Bind::Slot1, Digit1), (Bind::Slot2, Digit2), (Bind::Slot3, Digit3), (Bind::Slot4, Digit4)] {
        if is(keys, bind, old) { keys[bind as usize] = 0; }
    }
    if version < 7 && is(keys, Bind::Kick, KeyK) && !keys.contains(&default_for(Bind::Kick)) {
        keys[Bind::Kick as usize] = default_for(Bind::Kick);
    }
    let mut now = *keys;
    fill(&mut now);
    Bind::ALL.into_iter().map(|bind| Moved { bind, old: had[bind as usize], new: now[bind as usize] })
        .filter(|m| m.old != m.new && (1..=KEYS.len()).contains(&(m.old as usize))).collect()
}

/// The inspector's keys. None of them is in `KEYS`, so nobody can have bound one to anything else.
pub fn tool(k: KeyCode, shift: bool) -> Option<Tool> {
    let n = [F1, F2, F3, F4, F5, F6, F7, F8, F9].iter().position(|f| *f == k)? as u8 + 1;
    let of = |shift| Tool::ALL.into_iter().find(|t| t.key() == (n, shift));
    of(shift).or_else(|| of(false))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_new_loadout_keys_replace_only_old_inventory_defaults() {
        use winit::keyboard::KeyCode::*;
        use gem_ui::Bind::*;
        let c = |key| super::code(key).unwrap();
        let mut keys = [0; gem_ui::Bind::ALL.len()];
        for (bind, key) in [(Kick, KeyK), (Lamp, KeyL), (Mark, KeyH), (Slot1, Digit1), (Slot2, Digit2), (Slot3, KeyM), (Slot4, Digit4)] {
            keys[bind as usize] = c(key);
        }
        super::moved(&mut keys, 7);
        super::fill(&mut keys);
        for (bind, key) in [(Kick, KeyK), (Lamp, Backquote), (Mark, KeyJ), (Slot1, Digit4), (Slot2, Digit5), (Slot3, KeyM),
            (Slot4, Digit7), (LeftWeapon, Digit1), (BackWeapon, Digit2), (RightWeapon, Digit3), (Sheath, KeyH)]
        {
            assert_eq!(keys[bind as usize], c(key), "{bind:?}");
        }
    }

    #[test]
    fn a_new_bind_does_not_double_a_key_that_is_taken() {
        use winit::keyboard::KeyCode::*;
        let mut keys = [0; gem_ui::Bind::ALL.len()];
        super::fill(&mut keys);
        // Saved before there was a last one, by somebody who kicks with what became its key.
        (keys[7], keys[18]) = (super::code(KeyC).unwrap(), 0);
        super::fill(&mut keys);
        assert!((0..gem_ui::Bind::ALL.len()).all(|i| keys[i] != 0 && !keys[..i].contains(&keys[i])), "{keys:?}");
    }
    #[test]
    fn old_defaults_move_and_custom_keys_keep_their_binding() {
        use winit::keyboard::KeyCode::*;
        use gem_ui::Bind;
        let c = |k| super::code(k).unwrap();
        let old = [(Bind::Attack, KeyT), (Bind::NextWeapon, KeyR), (Bind::Kick, KeyK),
            (Bind::Lamp, KeyQ), (Bind::Offhand, KeyF), (Bind::Low, KeyN)];
        let mut keys = [0; Bind::ALL.len()];
        for (bind, key) in old { keys[bind as usize] = c(key); }
        keys[Bind::Mark as usize] = c(KeyY);
        super::moved(&mut keys, 2);
        super::fill(&mut keys);
        for (bind, key) in [(Bind::Attack, KeyR), (Bind::NextWeapon, KeyT), (Bind::Kick, KeyF),
            (Bind::Lamp, Backquote), (Bind::Offhand, KeyQ), (Bind::Low, ControlLeft), (Bind::Mark, KeyY)] {
            assert_eq!(keys[bind as usize], c(key), "{bind:?}");
        }
        let mut original = [0; Bind::ALL.len()];
        original[Bind::Kick as usize] = c(KeyQ);
        original[Bind::Lamp as usize] = c(KeyJ);
        original[Bind::Throw as usize] = c(KeyM);
        super::moved(&mut original, 0);
        super::fill(&mut original);
        assert_eq!((original[Bind::Kick as usize], original[Bind::Lamp as usize]), (c(KeyF), c(KeyJ)));
        assert_eq!((original[Bind::Throw as usize], original[Bind::ThrowItem as usize]), (c(KeyG), c(KeyM)));
        keys[Bind::Kick as usize] = c(KeyF);
        super::moved(&mut keys, 3);
        super::fill(&mut keys);
        assert_eq!(keys[Bind::Kick as usize], c(KeyF));
        assert_eq!(keys[Bind::Offhand as usize], c(KeyQ));

        keys[Bind::Bar as usize] = c(KeyF);
        keys[Bind::Kick as usize] = c(KeyK);
        super::moved(&mut keys, 6);
        super::fill(&mut keys);
        assert_eq!(keys[Bind::Bar as usize], c(KeyF));
        assert_eq!(keys[Bind::Kick as usize], c(KeyK));
        keys[Bind::Kick as usize] = 0;
        super::fill(&mut keys);
        assert!(![c(KeyF), c(KeyK)].contains(&keys[Bind::Kick as usize]));

        keys[Bind::Kick as usize] = c(KeyY);
        super::moved(&mut keys, 3);
        assert_eq!(keys[Bind::Kick as usize], c(KeyY));
    }

    #[test]
    fn saved_kick_on_k_moves_to_f_without_moving_the_throw_keys() {
        use gem_ui::Bind;
        use winit::keyboard::KeyCode::*;
        let c = |k| super::code(k).unwrap();
        let mut keys = [0; Bind::ALL.len()];
        keys[Bind::Kick as usize] = c(KeyK);
        keys[Bind::Throw as usize] = c(KeyM);
        let keys = keys.map(|n| n.to_string()).join(",");
        let load = |version| {
            let mut s = crate::game::settings_from(&format!("set1 kick={version} keys={keys}"));
            super::fill(&mut s.keys);
            s.keys
        };
        let old = load(6);
        assert_eq!(old[Bind::Kick as usize], c(KeyF));
        assert_eq!(old[Bind::Throw as usize], c(KeyM));
        assert_eq!(load(super::VERSION)[Bind::Kick as usize], c(KeyK));
    }

    #[test]
    fn whatever_key_is_moved_is_named() {
        use gem_ui::Bind;
        use winit::keyboard::KeyCode::*;
        let c = |k| super::code(k).unwrap();
        let none = [0; Bind::ALL.len()];
        let mut kick = none;
        kick[Bind::Kick as usize] = c(KeyK);
        let told: Vec<String> = super::moved(&mut { kick }, 6).into_iter().map(|m| m.says()).collect();
        assert_eq!(told, ["Kick is now F. It was K."]);
        let guard = super::Moved { bind: Bind::Guard, old: c(KeyV), new: c(KeyU) };
        assert_eq!(guard.says(), "Guard is now U. It was V.", "how it is used is for the options to say");
        assert!(super::moved(&mut { kick }, super::VERSION).is_empty() && super::moved(&mut { none }, 0).is_empty());
        // A key that was chosen stays, and nothing is said of it. Those that came with the game before are all named.
        let mut old = none;
        super::fill(&mut old);
        for (bind, key) in [(Bind::Lamp, KeyL), (Bind::Mark, KeyH), (Bind::Slot1, Digit1), (Bind::Slot2, Digit2), (Bind::Slot3, KeyM), (Bind::Slot4, Digit4),
            (Bind::LeftWeapon, F24), (Bind::BackWeapon, F24), (Bind::RightWeapon, F24), (Bind::Sheath, F24)]
        {
            old[bind as usize] = super::code(key).unwrap_or(0);
        }
        for version in 0..super::VERSION {
            let mut keys = old;
            let told = super::moved(&mut keys, version);
            super::fill(&mut keys);
            for bind in Bind::ALL {
                let (was, now) = (old[bind as usize], keys[bind as usize]);
                assert_eq!(told.iter().any(|m| (m.bind, m.old, m.new) == (bind, was, now)), was != 0 && was != now, "{bind:?}, saved by version {version}");
            }
            assert!(told.iter().any(|m| m.bind == Bind::Lamp) && told.iter().all(|m| m.bind != Bind::Slot3), "version {version}: {told:?}");
        }
    }

    #[test]
    fn a_tools_key_is_nobody_elses() {
        use winit::keyboard::KeyCode::*;
        let all = [F1, F2, F3, F4, F5, F6, F7, F8, F9];
        for t in gem_ui::Tool::ALL { assert!(all.iter().any(|k| super::tool(*k, t.key().1) == Some(t)), "{t:?}"); }
        assert!(all.iter().all(|k| super::code(*k).is_none()));
        assert_eq!((super::tool(F1, true), super::tool(F10, false), super::tool(KeyW, false)), (Some(gem_ui::Tool::Panel), None, None));
    }
    #[test]
    fn every_default_is_a_different_key() {
        let mut k = [0; gem_ui::Bind::ALL.len()];
        super::fill(&mut k);
        let mut s = k.to_vec();
        s.sort();
        s.dedup();
        assert_eq!(s.len(), gem_ui::Bind::ALL.len());
        assert!(k.iter().all(|c| super::name(*c) != "-"));
    }
}
