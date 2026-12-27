//! The buttons of the pad in hand, as they are written on it. `PadButton` says where a button is; what it is called is another thing on
//! each make: the lower one is A, a cross, or B.

use crate::draw::*;
use crate::hud::PadButton;
use crate::icons::Icon;
use crate::sheet::Nine;
use crate::SHOP;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PadKind { /// And whatever says nothing about itself: most pads are lettered so.
    #[default] Xbox, Sony, Nintendo, Deck }
impl PadKind {
    pub const ALL: [PadKind; 4] = [PadKind::Xbox, PadKind::Sony, PadKind::Nintendo, PadKind::Deck];
    /// By the maker's number on the wire, and the name if there is none.
    pub fn of(vendor: Option<u16>, name: &str) -> PadKind {
        let name = name.to_lowercase();
        let says = |words: &[&str]| words.iter().any(|w| name.contains(w));
        match vendor {
            Some(0x054c) => PadKind::Sony,
            Some(0x057e) => PadKind::Nintendo,
            _ if says(&["steam deck"]) => PadKind::Deck,
            _ if says(&["dualsense", "dualshock", "playstation", "ps4", "ps5"]) => PadKind::Sony,
            _ if says(&["nintendo", "switch pro", "joy-con"]) => PadKind::Nintendo,
            _ => PadKind::Xbox,
        }
    }
    /// What is written on it. None for what is drawn.
    pub fn label(self, b: PadButton) -> Option<&'static str> {
        use PadButton::*;
        use PadKind::*;
        Some(match (b, self) {
            (A | B | X | Y, Sony) => return None,
            (A, Nintendo) | (B, Xbox | Deck) => "B", (B, Nintendo) | (A, _) => "A", (X, Nintendo) => "Y", (Y, Nintendo) => "X", (X, _) => "X", (Y, _) => "Y",
            (Lb, Xbox) => "LB", (Rb, Xbox) => "RB", (Lt, Xbox) => "LT", (Rt, Xbox) => "RT",
            (Lb, Nintendo) => "L", (Rb, Nintendo) => "R", (Lt, Nintendo) => "ZL", (Rt, Nintendo) => "ZR",
            (Lb, _) => "L1", (Rb, _) => "R1", (Lt, _) => "L2", (Rt, _) => "R2",
            (LeftStick, _) => "L", (LeftClick, _) => "L3", (RightClick | RightHold, _) => "R3",
            (Up | Right | Down | Left | Start | Back | YHold | BackHold | LeftClickLt | LeftClickA | LeftClickB | LeftClickRb | LeftClickX, _) => return None,
        })
    }
}

/// Cross, circle, square and triangle, five by five.
fn shape(b: PadButton) -> Option<([&'static str; 5], Color)> {
    Some(match b {
        PadButton::A => (["#...#", ".#.#.", "..#..", ".#.#.", "#...#"], [130, 170, 250, 255]),
        PadButton::B => ([".###.", "#...#", "#...#", "#...#", ".###."], [244, 112, 98, 255]),
        PadButton::X => (["#####", "#...#", "#...#", "#...#", "#####"], [240, 140, 200, 255]),
        PadButton::Y => (["..#..", ".#.#.", ".#.#.", "#...#", "#####"], [90, 214, 180, 255]),
        _ => return None,
    })
}

/// One button, at most 12 tall. Returns its width, which is `pad_width` on every pad.
pub fn pad_glyph(pen: &mut Pen, x: f32, y: f32, b: PadButton) -> f32 {
    use PadButton::*;
    let pad = if SHOP { pen.pad } else { PadKind::Xbox };
    let label = pad.label(b);
    match b {
        A | B | X | Y | LeftStick => {
            pen.icon(Icon::PadFace, x, y);
            if let Some(l) = label {
                // In the colours of the letters where the make has any.
                let c = match (l, pad, b) { (_, PadKind::Nintendo | PadKind::Deck, _) | (_, _, LeftStick) => WHITE, ("A", ..) => [140, 214, 104, 255], ("B", ..) => [244, 112, 98, 255], ("X", ..) => [120, 184, 250, 255], _ => [250, 212, 96, 255] };
                pen.text(x + 3., y + 2., l, c, On::Bare);
            } else if SHOP && let Some((rows, c)) = shape(b) {
                for (j, row) in rows.iter().enumerate() { for (i, p) in row.bytes().enumerate() { if p == b'#' { pen.rect(r(x + 3. + i as f32, y + 3. + j as f32, 1., 1.), c); } } }
            }
        }
        Lb | Rb | Lt | Rt | LeftClick | RightClick | RightHold => {
            pen.nine(if matches!(b, Lt | Rt) { Nine::Trigger } else { Nine::Pad }, r(x, y, 17., 12.), WHITE);
            let l = label.unwrap_or_default();
            pen.text(x + ((17. - pen.width(l)) / 2.).ceil(), y + 2., l, WHITE, On::Bare);
            if b == RightHold { pen.text(x + 20., y + 2., "hold", TEXT, On::Shade); }
        }
        LeftClickLt | LeftClickA | LeftClickB | LeftClickRb | LeftClickX => {
            pad_glyph(pen, x, y, LeftClick);
            pen.text(x + 18., y + 2., "+", TEXT, On::Shade);
            pad_glyph(pen, x + 24., y, match b { LeftClickA => A, LeftClickB => B, LeftClickRb => Rb, LeftClickX => X, _ => Lt });
        }
        YHold | BackHold => { let w = pad_glyph(pen, x, y, if b == YHold { Y } else { Back }); pen.text(x + w + 3., y + 2., "hold", TEXT, On::Shade); return w + 3. + pen.width("hold"); }
        Start => pen.icon(Icon::PadStart, x, y + 2.),
        Back => pen.icon(Icon::PadBack, x, y + 2.),
        Up | Right | Down | Left => {
            pen.icon(Icon::PadDpad, x, y + 1.);
            // The arm in question is lit and stands proud, so it reads without colour.
            let (dx, dy, w, h) = match b { Up => (4., -1., 3., 4.), Down => (4., 6., 3., 4.), Left => (-1., 3., 5., 3.), _ => (7., 3., 5., 3.) };
            pen.rect(r(x + dx - 1., y + dy, w + 2., h + 2.), INK);
            pen.rect(r(x + dx, y + 1. + dy, w, h), GOLD);
        }
    }
    pad_width(b)
}
pub fn pad_width(b: PadButton) -> f32 { use PadButton::*; match b { Lb | Rb | Lt | Rt | LeftClick | RightClick => 17., RightHold | YHold | BackHold => 38., LeftClickLt | LeftClickA | LeftClickB | LeftClickRb | LeftClickX => 41., Start | Back => 13., _ => 11. } }
