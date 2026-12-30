//! Everything drawn over the dungeon: the readout, the map, the menus. Immediate mode, in the game's own pixels.
//!
//! The interface never touches the GPU or the platform. Each frame it is told what was pressed, reads the world, fills a
//! list of quads for the renderer, and returns what the player asked the shell to do.

use gem_core::{Delver, Item, Records, Weapon, World};

mod art;
mod cards;
mod chart;
mod draw;
mod figures;
mod font_body;
mod font_title;
mod grown;
mod forge;
mod handbook;
mod hud;
mod ground_pack;
mod locker;
mod village;
mod worlds;
mod road_orders;
mod barter;
pub mod market;
pub use ground_pack::{SET_DOWN, PUT_ON};
mod icons;
mod inspect;
mod knowhow;
mod lessons;
mod marks;
mod matter;
mod menus;
mod nav;
#[cfg(feature = "diagnostics")]
mod diagnostics;
mod options;
mod pages;
mod portraits;
mod power;
mod reckoning;
mod satchel;
mod says;
mod armory;
mod sheet;
mod sights;
mod strip;
#[cfg(test)]
mod tests;
mod touch;
mod glyphs;
mod ui;
mod friends;
pub mod channel;
pub use channel::{Channel, CourtyardAccess, Knock, Rune};
mod guests;
mod today;
mod which;

pub use hud::{PadButton, caption_of, pad_button};
/// Whether there can be a shop's program beside the game, with boards, other people's things and pads that are told apart. In a browser
/// there never is, and what is only for it is left out of what the page loads.
pub const SHOP: bool = cfg!(not(target_arch = "wasm32"));
pub use glyphs::PadKind;
pub use sheet::strokes;
pub use friends::{ADDRESS, Friends, Is, Mate, Party};
pub use guests::{Guest, Taken};
pub use today::{Proof, Row, Today};
pub use which::run_line;
pub use icons::Icon;
pub use inspect::{Bench, Panel, Tool};
pub use touch::{STICK_REACH, Touch, TouchRegion};
pub use strip::strip;
pub use ui::Ui;

/// Which texture a quad samples.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tex { /// The interface's own sheet from `Ui::sheet`: font, icons, frames. Texel (0,0) of it is solid white.
    Sheet, /// The game atlas's colour page, for showing real sprites in menus.
    Atlas, /// The minimap image, `UiFrame::map`.
    Map }
/// A textured rectangle in interface pixels, origin top-left, drawn in order. `color` multiplies the texel.
#[derive(Clone, Copy, Debug)]
pub struct Quad { pub x: f32, pub y: f32, pub w: f32, pub h: f32, /// Source rectangle in texels.
    pub src: [f32; 4], pub color: [u8; 4], pub tex: Tex }

/// A small RGBA image the interface redraws when what it shows changes. The renderer re-uploads when `version` moves.
#[derive(Clone, Debug, Default)]
pub struct MapImage { pub w: u32, pub h: u32, pub rgba: Vec<u8>, pub version: u32 }

/// What the picture is of, for whoever pours one picture into the next. `Boot` is only ever seen before the first frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Screen { #[default] Boot, Title, Choose, Deeds, Records, Options, /// The card between floors.
    Floor, Play, /// Also the naming table.
    Satchel, Map, /// Also the question before giving up.
    Pause, Crossroads, Won, Lost, Channel }
/// Middles of things on the status strip, in interface pixels. Right whenever the strip is drawn, and left as they were when it is not.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Anchors {
    /// The last life you still have.
    pub lives: (f32, f32), pub gems: (f32, f32), /// The mouth of the vessel.
    pub ether: (f32, f32), pub charges: (f32, f32), pub weapon: (f32, f32), pub lamp: (f32, f32), pub face: (f32, f32), pub belt: [(f32, f32); 4],
}

/// What the player's hand is at in the open satchel: the pocket it is over, if it is over one, and what it has taken up, with the pocket
/// that is from. What is from the belt has none.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Reach { pub over: Option<usize>, pub holds: Option<(Item, Option<usize>)> }

/// Reused every frame.
#[derive(Default)]
pub struct UiFrame { pub plane: Option<channel::PlanePicture>, pub socket_lit: bool, pub pack: Option<(usize, f32)>, pub casting: Option<(Item, u8)>, pub quads: Vec<Quad>, pub map: MapImage,
    pub screen: Screen, /// What was last chosen, or the middle of the screen when nothing was: where a pour should start from.
    pub focus: (f32, f32), pub anchors: Anchors, /// Only while the player sorts their own satchel.
    pub reach: Option<Reach> }

/// What the player pressed this frame, already translated from keyboard, mouse, pad or touch.
#[derive(Clone, Copy, Debug, Default)]
pub struct Press { pub up: bool, pub down: bool, pub left: bool, pub right: bool, pub accept: bool, pub back: bool,
    pub inventory: bool, pub pause: bool, pub map: bool,
    /// Mouse or finger in interface pixels, and whether it went down or came up this frame.
    pub pointer: Option<(f32, f32)>, pub down_now: bool, pub up_now: bool, pub held: bool, pub scroll: f32,
    pub secondary_down: bool, pub secondary_up: bool, pub secondary_held: bool,
    /// Shift with a click moves an item to the other row. A finger can bring one up from the strip.
    pub quick_move: bool, pub belt_drag: Option<usize>,
    pub belt_key: Option<usize>,
    pub belt_select: Option<usize>,
    /// A digit typed (for the seed, or an address), 10 for backspace, 11 for a point and 12 for a colon.
    pub digit: Option<u8>,
    /// A key pressed while the options screen is listening for one to bind: an opaque code the shell understands.
    pub raw_key: Option<u16>,
    /// Whether the blow's button, the heavy one's and the power's are still down when the picture ends. One that was only tapped is not.
    pub blow: bool, pub offhand: bool, pub heavy: bool, pub power: bool, pub combat: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Device { #[default] Keyboard, Pad, Touch }

/// Actions that can be bound to a key, in the order the options list them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bind { Up, Down, Left, Right, Sprint, Use, Attack, Kick, Lamp, Bar, Mark, DropKey, Inventory, Slot1, Slot2, Slot3, Slot4, NextWeapon, Power, Heavy, Quick, Offhand, Throw, Jump, Low, Guard, ThrowItem, LeftWeapon, BackWeapon, RightWeapon, Sheath }
impl Bind {
    pub const ALL: [Bind; 31] = [Bind::Up, Bind::Down, Bind::Left, Bind::Right, Bind::Sprint, Bind::Use, Bind::Attack, Bind::Kick, Bind::Lamp, Bind::Bar, Bind::Mark, Bind::DropKey, Bind::Inventory, Bind::Slot1, Bind::Slot2, Bind::Slot3, Bind::Slot4, Bind::NextWeapon, Bind::Power, Bind::Heavy, Bind::Quick, Bind::Offhand, Bind::Throw, Bind::Jump, Bind::Low, Bind::Guard, Bind::ThrowItem, Bind::LeftWeapon, Bind::BackWeapon, Bind::RightWeapon, Bind::Sheath];
    pub const LOADOUT: [Bind; 4] = [Bind::LeftWeapon, Bind::BackWeapon, Bind::RightWeapon, Bind::Sheath];
    pub fn keyboard_only(self) -> bool { self == Bind::ThrowItem || Self::LOADOUT.contains(&self) }
}

/// Kept between sessions. The interface edits it in place; the shell saves it when `Ui::frame` says it changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub volume: f32, pub music: f32, pub shake: bool, pub flashes: bool, pub toggle_sprint: bool, pub captions: bool, pub subtitles: bool, /// What is said stands over the head of whoever says it, and not at the foot of the picture.
    pub over_heads: bool, pub high_contrast: bool,
    /// 1 or 2: whole-pixel scales only.
    pub ui_scale: u32, pub fullscreen: bool, pub touch_controls: bool,
    /// One key code per `Bind`, as the shell numbers them.
    pub keys: [u16; Bind::ALL.len()],
    /// A chosen fitting or device. A confirmed gem can only be spent from the satchel.
    pub quick: u8, pub toggle_heavy: bool, pub assist: bool,
    pub pad_deadzone: f32, pub left_touch: bool, /// Fewer buttons: Use also bars a door, and the weapons go round through empty hands.
    pub simple: bool,
    /// Horizontal field of view at 16:9, in degrees, 70 to 110; how fast the view turns, 0.2 to 3, on mouse, stick and finger alike.
    pub fov: f32, pub sensitivity: f32, pub invert_y: bool, /// The view rocks with each step.
    pub bob: bool, /// What is worn over the face, what lands on it, and the blinks that clear it.
    pub eyes: bool,
    /// Reduced motion: pictures fade into each other instead of pouring, and nothing on the strip comes loose.
    pub calm: bool, /// The crosshair tells armour from flesh, and a limb that gives way.
    pub marks: bool, /// How much a blow leaves on the player besides the heart it took.
    pub wounds: gem_core::wounds::Bites,
    /// Which of `QUALITY` the picture is drawn at.
    pub quality: u32, /// Which of `SHARP`.
    pub sharp: u32, /// Which of `PREFER`, and of `RATE`.
    pub prefer: u32, pub rate: u32,
}
/// How finely the scene is drawn: left to the renderer, then its steps from the best to the cheapest.
pub const QUALITY: [&str; 4] = ["Automatic", "Full", "Lighter", "Coarse"];
/// How many of the screen's pixels make one of the scene's, each way: left to the renderer, one, two, three, or as many as one of the art takes.
pub const SHARP: [&str; 5] = ["Automatic", "Native", "Half", "Third", "Retro"];
/// What the renderer keeps to when it is left to it and cannot have both: the first is as sharp as can be at ninety pictures a second.
pub const PREFER: [&str; 3] = ["Both", "Smooth", "Sharp"];
/// Pictures a second in a window of our own: as the screen shows them, at most so many, or as many as will go.
pub const RATE: [&str; 6] = ["Screen", "60", "120", "144", "240", "Unlimited"];
impl Default for Settings {
    fn default() -> Self { Settings { volume: 0.8, music: 0.6, shake: true, flashes: true, toggle_sprint: false, captions: false, subtitles: true, over_heads: true, high_contrast: false, ui_scale: 1, fullscreen: false, touch_controls: false, keys: [0; Bind::ALL.len()], quick: 5, toggle_heavy: false, assist: true, pad_deadzone: 0.22, left_touch: false, simple: false, fov: 90., sensitivity: 1., invert_y: false, bob: true, eyes: true, calm: false, marks: true, wounds: Default::default(), quality: 0, sharp: 0, prefer: 0, rate: 0 } }
}

/// How loud somebody says it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Loud { Whispered, #[default] Said, Shouted }
/// What can be heard somebody saying just now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Speech<'a> { pub who: &'a str, /// The number of whoever it is among the mobs.
    pub mob: u32, /// When it began: by this and by who it is one line is told from the next.
    pub at: f64, pub text: &'a str, /// So many of its letters have been spoken, and so many seconds it still takes.
    pub spoken: usize, pub left: f32, pub loud: Loud, pub afraid: bool,
    /// It goes on while a menu is open.
    pub over_menu: bool }
/// What the shell tells the interface each frame.
pub struct Ctx<'a> {
    pub speech: Option<Speech<'a>>,
    /// Interface size in its own pixels: about 640 x 360, never less than 480 x 270.
    pub w: f32, pub h: f32, /// Seconds since the program started, and since last frame.
    pub time: f32, pub dt: f32,
    pub press: Press, pub device: Device,
    /// The run, or None on the title screen.
    pub world: Option<&'a World>, pub paused: bool, /// Where the player is looking, which decides what is left and right of them.
    pub view: gem_core::View,
    pub records: &'a Records, pub can_resume: bool, pub version: &'a str,
    /// The name of a bound key, for prompts and the options screen.
    pub key_name: &'a dyn Fn(u16) -> String,
    /// Where a world position is on the interface, for prompts that point at things.
    pub to_screen: &'a dyn Fn(f32, f32, f32) -> (f32, f32),
    /// Whether this build can close itself (the desktop one can).
    pub can_exit: bool,
    /// The inspector, while it is open.
    pub panel: Option<&'a Panel>, /// Whether there is an inspector to open here.
    pub tools: bool,
}

/// By their places in the list: go to one, found another, or take one away for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldDo { Open(usize), New, Delete(usize) }
/// What the player asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Start { delver: Delver, seed: Option<u32> }, Resume, Pause(bool), Quit, /// To the title, with the run kept as it stands.
    Leave, /// Of the page of the worlds.
    World(WorldDo), Exit,
    /// At a forge, an anvil or lit coals: one of the things `World::bench` lists.
    Work(gem_core::craft::Work),
    Bench(u8), Practice,
    ReadyItem(usize), UseItem(usize), /// Out of that place of the satchel, to where the player looks.
    Toss(usize), Swap(usize, usize), Equip(Weapon), EquipIn(gem_core::wield::Hand, Weapon), ReadySupport(gem_core::wield::Hand, gem_core::wield::Support), Guess(Vec<(Item, Item)>),
    /// At the crossroads: face the Crown Warden, or go round again at double the danger. Also offered after winning.
    FaceCrown, ContinueCycle,
    /// At the crossroads: leave now with the haul, which is a win.
    ClimbOut,
    ClearRecords, SettingsChanged, /// A line has been said, and need never be said again.
    Told(String),
    /// Play a small interface sound: 0 move, 1 accept, 2 back, 3 refused.
    Sound(u8), /// Of two runs on two machines, the one of this machine goes on, or the other.
    Which { here: bool }, /// Down into the dungeon of the day.
    Today, /// Into the lab, to see that one of what others have made.
    Visit(usize), /// Of the page for playing with friends.
    Party(Party),
    Market(market::MarketAction),
    /// From the belt into an open satchel on the floor, or back.
    Pack(usize, usize, usize, Item), WearPack, AssignLoadout(gem_core::wield::Hand, Weapon), AssignBack(Weapon), SheathLoadout, ChooseFind(Weapon, u32), Share(gem_core::share::Share), Locker(gem_core::locker::Locker), ToLocker, Strap(Weapon), LayArm(Weapon), StowArm(Weapon), ThrowArm, Unarmed,
}
