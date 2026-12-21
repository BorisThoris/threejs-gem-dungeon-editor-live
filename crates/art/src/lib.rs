//! What every picture in the game is called, how it is laid out, and the baked atlas itself.
//!
//! All art is baked by `cargo run -p gem_art --bin bake --release`, from `gem_matter`'s models and the surface painters:
//! one model gives every frame, its lighting normals and its depth. The game only ever loads the result. Creatures,
//! furniture and doors are not pictures any more: the game builds them out of grains.

// ------------------------------------------------------------------ sizes (the bake and the renderer must agree)
/// Pixels per world unit (one tile), for walls, floors, ceilings and what is laid on them alike.
///
/// Whatever stands is seen straight on: a point `right`, `h` above its feet lands at `anchor + (right, -h) * PPU`.
/// Whatever lies flat, and every floor and ceiling, is seen from straight above with north up.
/// Hung things and doors are seen face-on, right as the viewer sees it, with the anchor at the foot of the wall.
pub const PPU: f32 = 32.;
/// Hands are drawn for a screen this big, 1:1, their anchor on the middle of its bottom edge. They go on for
/// `HAND_HANG` more rows below the anchor, so they can bob up without showing where they end.
pub const HAND_SCREEN: (u32, u32) = (640, 360);
pub const HAND_HANG: i32 = 24;

/// Direction index for sprites with 8 directions: 0 faces the viewer's right, 1 right and towards them, 2 straight at
/// them, 3 left and towards, 4 left, 5 left and away, 6 straight away, 7 right and away. So for something facing
/// `face`, seen along a line of sight pointing `sight`: `dir8(face - sight - PI / 2)`.
pub fn dir8(angle: f32) -> usize { ((angle / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize }

pub struct AnimSpec { pub name: &'static str, pub frames: u32, pub fps: f32, pub looped: bool }
pub struct SpriteSpec { pub name: &'static str, pub dirs: u32, pub anims: &'static [AnimSpec] }

const fn a(name: &'static str, frames: u32, fps: f32, looped: bool) -> AnimSpec { AnimSpec { name, frames, fps, looped } }
const STILL: &[AnimSpec] = &[a("idle", 1, 1., true)];
const V4: &[AnimSpec] = &[a("v0", 1, 1., true), a("v1", 1, 1., true), a("v2", 1, 1., true), a("v3", 1, 1., true)];
/// Delvers are only ever seen on cards: facing the viewer, and falling (the last frame lies still).
const DELVER: &[AnimSpec] = &[a("idle", 4, 5., true), a("dead", 4, 8., false)];
/// A swing: 0 and 1 draw back, 2 is the blow, 3 follows through, 4 and 5 come home.
const BLADE: &[AnimSpec] = &[a("idle", 1, 1., true), a("swing", 6, 16., false)];
/// A shot: 0 is the flash, 1 the kick with the last of the fire, 2 the arm coming down. Smoke is left to particles.
const GUN: &[AnimSpec] = &[a("idle", 1, 1., true), a("fire", 3, 14., false), a("reload", 6, 7., false)];

macro_rules! sprites {
    ($($(#[$m:meta])* $v:ident $name:literal $dirs:literal $anims:expr;)+) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        #[repr(u16)]
        pub enum Sprite { $($(#[$m])* $v),+ }
        impl Sprite {
            pub const ALL: &'static [Sprite] = &[$(Sprite::$v),+];
            pub fn spec(self) -> &'static SpriteSpec { &SPECS[self as usize] }
        }
        pub static SPECS: &[SpriteSpec] = &[$(SpriteSpec { name: $name, dirs: $dirs, anims: $anims }),+];
    };
}
// A thing stands on its anchor. Things hung on walls have their anchor at the wall's foot and the picture above it.
sprites! {
    // What is left after the world went over to grains: cards, icons, marks on floors and walls, the surfaces, and the
    // hands until the renderer draws them as figures too.
    Vagrant "vagrant" 1 DELVER; Robber "robber" 1 DELVER; Ratcatcher "ratcatcher" 1 DELVER; Courier "courier" 1 DELVER; Pilgrim "pilgrim" 1 DELVER;
    /// The boss, on the title card.
    Crown "crown" 1 &[a("idle", 4, 5., true)];
    // Items and loot, standing, as the menus show them.
    Rattle "rattle" 1 STILL; Bomb "bomb" 1 STILL; Ward "ward" 1 STILL; Snare "snare" 1 STILL; Gem "gem" 1 STILL;
    /// Potion colours: cloudy, amber, inky, green.
    Potion "potion" 1 V4; Scroll "scroll" 1 STILL;
    // In Weapon order, then in Relic order.
    WSword "w_sword" 1 STILL; WSpear "w_spear" 1 STILL; WAxe "w_axe" 1 STILL; WPistol "w_pistol" 1 STILL; WBlunderbuss "w_blunderbuss" 1 STILL;
    RChit "r_chit" 1 STILL; RTally "r_tally" 1 STILL; RRod "r_rod" 1 STILL; RHood "r_hood" 1 STILL; RCant "r_cant" 1 STILL; RCut "r_cut" 1 STILL;
    // Flat on the floor, seen from above, at most one tile across; the anchor is the tile's centre.
    Flag "flag" 1 &[a("whole", 1, 1., true), a("cracked", 1, 1., true), a("fallen", 1, 1., true)];
    /// Glowing marks laid over a plate: four runes and the pips 1..=6.
    Glyph "glyph" 1 &[a("rune0", 1, 1., true), a("rune1", 1, 1., true), a("rune2", 1, 1., true), a("rune3", 1, 1., true), a("pip1", 1, 1., true), a("pip2", 1, 1., true), a("pip3", 1, 1., true), a("pip4", 1, 1., true), a("pip5", 1, 1., true), a("pip6", 1, 1., true)];
    /// Soot where something burnt.
    Scorch "scorch" 1 V4;
    // Hung on a wall, seen face-on; the anchor is at the wall's foot. The stair's arch is 3 wide and 2.6 high. The crack
    // is only a crack, to lay over a wall.
    Torch "torch" 1 &[a("idle", 6, 10., true)]; Writing "writing" 1 STILL; Stairs "stairs" 1 STILL; CrackFace "crack_face" 1 STILL;
    // First-person, right hand unless it says otherwise. See HAND_SCREEN.
    HandSword "hand_sword" 1 BLADE; HandSpear "hand_spear" 1 BLADE; HandAxe "hand_axe" 1 BLADE; HandPistol "hand_pistol" 1 GUN; HandBlunderbuss "hand_blunderbuss" 1 GUN;
    /// The left hand, open, in a gauntlet: it lands on frame 2.
    HandShove "hand_shove" 1 &[a("shove", 5, 16., false)];
    /// The left hand, holding up the lantern.
    HandLantern "hand_lantern" 1 &[a("idle", 4, 8., true)];
    // Seamless surfaces, in Biome order; anchors are top-left. Floors and ceilings are 8 x 8 units = 256 x 256 px, wrapping
    // both ways, column = east and row = south for both. Walls are 8 units along by 4 high = 256 x 128 px, wrapping along;
    // the bottom row is the wall's foot, and above 4 units it starts again from the bottom.
    FloorTimber "floor_timber" 1 STILL; FloorStone "floor_stone" 1 STILL; FloorMoss "floor_moss" 1 STILL; FloorCistern "floor_cistern" 1 STILL; FloorEmber "floor_ember" 1 STILL; FloorBone "floor_bone" 1 STILL;
    WallTimber "wall_timber" 1 STILL; WallStone "wall_stone" 1 STILL; WallMoss "wall_moss" 1 STILL; WallCistern "wall_cistern" 1 STILL; WallEmber "wall_ember" 1 STILL; WallBone "wall_bone" 1 STILL;
    CeilTimber "ceil_timber" 1 STILL; CeilStone "ceil_stone" 1 STILL; CeilMoss "ceil_moss" 1 STILL; CeilCistern "ceil_cistern" 1 STILL; CeilEmber "ceil_ember" 1 STILL; CeilBone "ceil_bone" 1 STILL;
}

/// One frame's place on the atlas. (ax, ay) is the anchor, measured from the rect's top-left corner; it may lie outside.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x: u16, pub y: u16, pub w: u16, pub h: u16, pub ax: i16, pub ay: i16 }

/// Three same-sized pages sharing one layout.
///
/// * `color`: RGB albedo, A = 0 where the pixel is empty and 255 elsewhere.
/// * `aux`: R, G = normal, `n * 0.5 + 0.5`: R towards the picture's right, G towards its top; the third component faces
///   the viewer and is never negative. (On a floor that is east, north, up; on a ceiling east, north, down.)
///   B = how far that point stands out towards the viewer from the anchor's plane, in units: `128 + round(d * 32)`.
///   For hands the plane is 1.6 units ahead of the eye.
///   A = how strongly the pixel gives off its own albedo.
///   Sprites only the interface draws, everything before `Flag` and the torch, have nothing on this page.
pub struct Atlas { pub w: u32, pub h: u32, pub color: Vec<u8>, pub aux: Vec<u8>, frames: Vec<Rect>, first: Vec<u32> }

impl Atlas {
    /// The atlas baked into the binary.
    pub fn load() -> Atlas {
        Atlas::decode(include_bytes!("../../../assets/color.png"), include_bytes!("../../../assets/shape.png"), include_bytes!("../../../assets/atlas.bin"))
    }

    pub fn decode(color: &[u8], aux: &[u8], table: &[u8]) -> Atlas {
        let read = |bytes: &[u8]| {
            let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
            d.set_transformations(png::Transformations::EXPAND);
            let mut r = d.read_info().expect("atlas page");
            let mut out = vec![0; r.output_buffer_size().expect("atlas page size")];
            let info = r.next_frame(&mut out).expect("atlas page pixels");
            assert_eq!(info.color_type, png::ColorType::Rgba, "atlas pages are RGBA8");
            (info.width, info.height, out)
        };
        let (w, h, color) = read(color);
        let (_, _, aux) = read(aux);
        let mut frames = Vec::with_capacity(table.len() / 12);
        for c in table.as_chunks::<12>().0 {
            let u = |i: usize| u16::from_le_bytes([c[i], c[i + 1]]);
            frames.push(Rect { x: u(0), y: u(2), w: u(4), h: u(6), ax: u(8) as i16, ay: u(10) as i16 });
        }
        let mut first = Vec::with_capacity(SPECS.len());
        let mut n = 0;
        for s in SPECS {
            first.push(n);
            n += frame_count(s);
        }
        assert_eq!(n as usize, frames.len(), "atlas.bin does not match the sprite table: run the bake");
        Atlas { w, h, color, aux, frames, first }
    }

    /// Frames are stored sprite by sprite, anim by anim, direction by direction.
    pub fn rect(&self, s: Sprite, anim: usize, dir: usize, frame: usize) -> Rect {
        let spec = s.spec();
        let before: u32 = spec.anims[..anim].iter().map(|a| a.frames * spec.dirs).sum();
        let an = &spec.anims[anim];
        let frame = (frame as u32).min(an.frames - 1);
        self.frames[(self.first[s as usize] + before + (dir as u32 % spec.dirs) * an.frames + frame) as usize]
    }

    /// The frame showing `t` seconds into an animation.
    pub fn at(&self, s: Sprite, anim: usize, angle: f32, t: f32) -> Rect {
        let an = &s.spec().anims[anim];
        let f = (t.max(0.) * an.fps) as u32;
        self.rect(s, anim, dir8(angle), if an.looped { f % an.frames } else { f.min(an.frames - 1) } as usize)
    }
}

pub fn frame_count(s: &SpriteSpec) -> u32 { s.anims.iter().map(|a| a.frames * s.dirs).sum() }
/// Index of an animation by name. Panics on a name the table does not have, which a test would catch.
pub fn anim(s: Sprite, name: &str) -> usize {
    s.spec().anims.iter().position(|a| a.name == name).unwrap_or_else(|| panic!("{} has no {name}", s.spec().name))
}
