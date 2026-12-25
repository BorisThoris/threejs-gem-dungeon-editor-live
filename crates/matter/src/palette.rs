//! The master palette: every colour in the game, as ramps from shadow to light. Shadows drift to violet and blue,
//! lights to straw. Neighbouring ramps share their ends, so the whole set stays at 64 colours.

use crate::Stuff;
use crate::space::V;

pub type Ramp = &'static [u32];
pub const INK: u32 = 0x0f0c16;

pub const IRON: Ramp = &[0x1a1922, 0x2b2d3a, 0x434a59, 0x687481, 0x9aa8a9, 0xd8dccb];
pub const DARK_IRON: Ramp = &[0x15121b, 0x231f2a, 0x37313c, 0x52494f, 0x7a6a66, 0xb09a83];
pub const RUST: Ramp = &[0x211521, 0x40212a, 0x6b332f, 0x984f36, 0xc27a47, 0xe6b26c];
pub const STONE: Ramp = &[0x1f1d29, 0x302d3a, 0x47424c, 0x635b5e, 0x857a72, 0xb0a48f];
pub const LEATHER: Ramp = &[0x211521, 0x3a232b, 0x5a3730, 0x825137, 0xb07a48, 0xe0b26e];
pub const WOOD: Ramp = &[0x1f1720, 0x33242a, 0x4d3730, 0x6e5039, 0x967149, 0xc79f68];
pub const DRAB: Ramp = &[0x211521, 0x3b2a30, 0x5c443d, 0x856650, 0xb0906a, 0xd9c08d];
pub const VIOLET: Ramp = &[0x18132a, 0x2a1d42, 0x432d5e, 0x65467c, 0x92699a, 0xcf9db4];
pub const TEAL: Ramp = &[0x12202b, 0x183744, 0x21565c, 0x36807a, 0x6bb096, 0xbfe0b0];
pub const MOSS: Ramp = &[0x141d22, 0x20312b, 0x344a31, 0x546a37, 0x839046, 0xc2bd68];
pub const BLUE: Ramp = &[0x18132a, 0x222b52, 0x30497d, 0x4775a8, 0x79abc8, 0xc4e2d9];
pub const RED: Ramp = &[0x211521, 0x4a1a2b, 0x7f2431, 0xb93c37, 0xe07148, 0xf5b273];
pub const GOLD: Ramp = &[0x3a232b, 0x6b3f27, 0xa5682c, 0xd99a3c, 0xf5cf66, 0xfff2b0];
pub const BONE: Ramp = &[0x3b2a30, 0x5f4c48, 0x8d7862, 0xbba67f, 0xdfd0a3, 0xf8f0d2];
pub const LINEN: Ramp = &[0x302d3a, 0x565266, 0x86808c, 0xb8b0a6, 0xe0d8c0, 0xf8f0d2];
/// Snow, as it is pressed.
pub const SNOW: Ramp = &[0x8fa3b8, 0xaebfd0, 0xc9d6e2, 0xdee7ef, 0xeef3f8, 0xfafcff];
pub const SKIN: Ramp = &[0x3a232b, 0x7a4138, 0xb06d4c, 0xdca06f, 0xf5cf9a];
pub const FIRE: Ramp = &[0x7f2431, 0xc9361f, 0xf0701f, 0xffae3b, 0xffe38a, 0xfffbe0];
pub const GEM: Ramp = &[0x183744, 0x127d92, 0x2cc3cc, 0x86efe0, 0xeafff2];
/// Stone that falls upwards: the blue of far hills.
pub const PALE: Ramp = &[0x222b52, 0x4775a8, 0x79abc8, 0xc4e2d9, 0xf8f0d2];
/// The substance itself. Its light is nobody else's but the gems'.
pub const ETHER: Ramp = &[0x183744, 0x127d92, 0x2cc3cc, 0x78f0dc, 0xeafff2];
pub const BLACK: Ramp = &[0x0f0c16, 0x0f0c16, 0x15121b, 0x1a1922];

#[derive(Clone, Copy)]
pub struct Mat {
    pub ramp: Ramp,
    /// Texture in the shape's own space, in ramp steps.
    pub pat: Option<fn(V) -> f32>,
    /// How much of its own colour it gives off.
    pub glow: f32,
    /// Ramp steps up or down overall.
    pub bias: f32,
    /// 0 paints it flat, 1 shades it fully.
    pub gain: f32,
    /// Glint, in ramp steps.
    pub spec: f32,
    /// Survives when only a sliver of it falls in a pixel: blades, shafts, chains.
    pub thin: bool,
    /// Not drawn at all, but it still hides and can be cut into.
    pub void: bool,
    /// What it is, where the colour does not say.
    pub stuff: Option<Stuff>,
    /// Its grains are so much bigger than the rest of the figure's: leaves on a tree whose bark one stands in front of.
    pub big: f32,
    /// How unevenly they sit, in their own width: leaves do not lie like tiles.
    pub rough: f32,
    /// Where something else runs through it, in the shape's own space, and what: like an ore in stone.
    pub seam: Option<&'static Seam>,
}
pub struct Seam { pub runs: fn(V) -> bool, pub rgb: [u8; 3], pub stuff: Stuff, pub glow: u8 }
pub const fn mat(ramp: Ramp) -> Mat { Mat { ramp, pat: None, glow: 0., bias: 0., gain: 1., spec: 0., thin: false, void: false, stuff: None, big: 1., rough: 0., seam: None } }
pub const VOID: Mat = Mat { void: true, ..mat(BLACK) };
impl Mat {
    pub const fn up(self, b: f32) -> Mat { Mat { bias: self.bias + b, ..self } }
    pub const fn pat(self, f: fn(V) -> f32) -> Mat { Mat { pat: Some(f), ..self } }
    pub const fn spec(self, s: f32) -> Mat { Mat { spec: s, ..self } }
    pub const fn of(self, s: Stuff) -> Mat { Mat { stuff: Some(s), ..self } }
    pub const fn big(self, b: f32) -> Mat { Mat { big: b, ..self } }
    pub const fn rough(self, r: f32) -> Mat { Mat { rough: r, ..self } }
    pub const fn seam(self, s: &'static Seam) -> Mat { Mat { seam: Some(s), ..self } }
    pub const fn thin(self) -> Mat { Mat { thin: true, ..self } }
    pub const fn glow(self, g: f32) -> Mat { Mat { glow: g, gain: 0.45, ..self } }
    pub const fn flat(self, gain: f32) -> Mat { Mat { gain, ..self } }
}

pub const STEEL: Mat = mat(IRON).spec(1.6);
pub const PLATE: Mat = mat(DARK_IRON).spec(1.4);
pub const BRASS: Mat = mat(GOLD).spec(1.);
pub const HIDE: Mat = mat(LEATHER);
pub const ROCK: Mat = mat(STONE);
pub const FLESH: Mat = mat(SKIN).up(0.3);
pub const PIT: Mat = mat(BLACK).flat(0.3);

/// A ramp, some steps lighter or darker.
pub const fn mt(ramp: Ramp, up: f32) -> Mat { mat(ramp).up(up) }
/// What a colour is usually made of. Black is only the dark inside something.
pub fn stuff_of(r: Ramp) -> Option<Stuff> {
    use Stuff::*;
    let is = |of: &[Ramp]| of.contains(&r);
    if is(&[BONE]) { Some(Bone) } else if is(&[IRON, DARK_IRON, RUST]) { Some(Iron) } else if is(&[STONE]) { Some(Stone) } else if is(&[WOOD]) { Some(Wood) }
    else if is(&[SKIN, MOSS]) { Some(Flesh) } else if is(&[GOLD]) { Some(Gold) } else if is(&[GEM]) { Some(Gem) } else if is(&[ETHER]) { Some(Ether) } else if is(&[PALE]) { Some(Lightstone) } else if is(&[FIRE]) { Some(Ember) }
    else if is(&[BLACK]) { None } else { Some(Cloth) }
}
