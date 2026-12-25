//! Keys as small numbers, so settings can be saved and the interface need not know what a keyboard is.

use gem_ui::{Bind, Tool};
use winit::keyboard::KeyCode::{self, *};

/// A key's code is its place here, plus one. Append only: saved settings refer to it.
const KEYS: &[(KeyCode, &str)] = &[
    (KeyA, "A"), (KeyB, "B"), (KeyC, "C"), (KeyD, "D"), (KeyE, "E"), (KeyF, "F"), (KeyG, "G"), (KeyH, "H"), (KeyI, "I"), (KeyJ, "J"), (KeyK, "K"), (KeyL, "L"), (KeyM, "M"),
    (KeyN, "N"), (KeyO, "O"), (KeyP, "P"), (KeyQ, "Q"), (KeyR, "R"), (KeyS, "S"), (KeyT, "T"), (KeyU, "U"), (KeyV, "V"), (KeyW, "W"), (KeyX, "X"), (KeyY, "Y"), (KeyZ, "Z"),
    (Digit0, "0"), (Digit1, "1"), (Digit2, "2"), (Digit3, "3"), (Digit4, "4"), (Digit5, "5"), (Digit6, "6"), (Digit7, "7"), (Digit8, "8"), (Digit9, "9"),
    (ShiftLeft, "Shift"), (ShiftRight, "R Shift"), (ControlLeft, "Ctrl"), (ControlRight, "R Ctrl"), (AltLeft, "Alt"), (AltRight, "R Alt"), (Space, "Space"), (Tab, "Tab"), (CapsLock, "Caps"),
    (ArrowUp, "Up"), (ArrowDown, "Down"), (ArrowLeft, "Left"), (ArrowRight, "Right"), (Comma, ","), (Period, "."), (Slash, "/"), (Semicolon, ";"), (Quote, "'"), (BracketLeft, "["), (BracketRight, "]"),
    (Minus, "-"), (Equal, "="), (Backquote, "`"), (Backslash, "\\"), (Backspace, "Back"), (Insert, "Ins"), (Delete, "Del"), (Home, "Home"), (End, "End"), (PageUp, "PgUp"), (PageDown, "PgDn"),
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
        Bind::Up => KeyW, Bind::Down => KeyS, Bind::Left => KeyA, Bind::Right => KeyD, Bind::Sprint => ShiftLeft, Bind::Use => KeyE, Bind::Attack => Space, Bind::Shove => KeyQ,
        Bind::Lamp => KeyF, Bind::Bar => KeyB, Bind::Mark => KeyG, Bind::DropKey => KeyX, Bind::Inventory => KeyI, Bind::Slot1 => Digit1, Bind::Slot2 => Digit2, Bind::Slot3 => Digit3, Bind::Slot4 => Digit4, Bind::NextWeapon => KeyR, Bind::Power => KeyC, Bind::Heavy => KeyV, Bind::Quick => KeyZ,
    }).unwrap_or(0)
}
/// A bind nobody has set (0) takes its default; or, if that key does something else by now, one that does nothing.
pub fn fill(keys: &mut [u16; 21]) {
    for i in 0..keys.len() {
        if keys[i] != 0 && keys[i] as usize <= KEYS.len() { continue; }
        let own = default_for(Bind::ALL[i]);
        keys[i] = if !keys.contains(&own) { own } else { (1..=KEYS.len() as u16).find(|k| !keys.contains(k) && Bind::ALL.iter().all(|b| default_for(*b) != *k)).unwrap_or(own) };
    }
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
    fn a_new_bind_does_not_double_a_key_that_is_taken() {
        use winit::keyboard::KeyCode::*;
        let mut keys = [0; 21];
        super::fill(&mut keys);
        // Saved before there was a last one, by somebody who shoves with what became its key.
        (keys[7], keys[18]) = (super::code(KeyC).unwrap(), 0);
        super::fill(&mut keys);
        assert!((0..21).all(|i| keys[i] != 0 && !keys[..i].contains(&keys[i])), "{keys:?}");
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
        let mut k = [0; 21];
        super::fill(&mut k);
        let mut s = k.to_vec();
        s.sort();
        s.dedup();
        assert_eq!(s.len(), 21);
        assert!(k.iter().all(|c| super::name(*c) != "-"));
    }
}
