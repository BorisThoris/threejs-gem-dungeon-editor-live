//! The inspector: what the thing under the crosshair is made of, what lies about in the world, and in the lab the keys that
//! change it. A tool, not part of the game: the shell opens it, and shut it is never even asked for.

use crate::draw::*;
use crate::hud::bar;
use crate::sheet::Nine;
use crate::*;
use gem_core::bench::{Sheet, ZONES};
use gem_core::inspect::{AIR, Lens, Look, What};

/// Everything the tools can be told to do. Which key does it is said here and nowhere else; none of them can be bound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool { /// Opens the panel, and shuts it.
    Panel, /// The next way of colouring the picture.
    Lens, /// Only in the lab, from here on. Time stands still, or goes on.
    Hold, /// Time stands still, but for one step.
    Step, /// The lab as it was a moment ago, standing still; and again, further back.
    Back, /// The lab as it was at first.
    Over, /// A quarter of the speed, a sixteenth, and full again.
    Slow, /// Another page of the workbench.
    Page, PageBack, /// The next row of the page.
    Row, /// Turns that row up, and down.
    More, Less, /// Does what the page is for, where the eyes are.
    Do, /// The page is in the player's hand, in place of the weapon: a blow does it, the wheel turns the row, a shove goes to the next.
    Hand }
impl Tool {
    pub const ALL: [Tool; 14] = [Tool::Panel, Tool::Lens, Tool::Hold, Tool::Step, Tool::Page, Tool::Row, Tool::Less, Tool::More, Tool::PageBack, Tool::Hand, Tool::Slow, Tool::Back, Tool::Over, Tool::Do];
    /// The number of its function key, and whether Shift is held with it.
    pub fn key(self) -> (u8, bool) { use Tool::*; match self { Panel => (1, false), Lens => (2, false), Hold => (3, false), Hand => (3, true), Step => (4, false), Back => (4, true), Over => (5, false), Slow => (6, false), Page => (7, false), PageBack => (7, true), Do => (8, false), Row => (8, true), More => (9, false), Less => (9, true) } }
}

/// What the panel has to show, gathered by whoever runs the world.
#[derive(Clone)]
pub struct Panel { pub look: Option<Look>, /// What is in it, when it is a thing that holds something.
    pub inside: Option<&'static str>, pub lens: Lens, /// Milliseconds the rules and the interface take of a frame.
    pub work: f32, /// Only in the lab.
    pub bench: Option<Bench> }
/// How the lab is set.
#[derive(Clone)]
pub struct Bench { pub held: bool, /// It goes at one part in this many of full speed.
    pub slow: u32, /// The page is in hand, and how many seconds can be gone back.
    pub hand: bool, pub back: f32, /// The page itself. One without rows or text shows what is looked at.
    pub sheet: Sheet }

const ROW: f32 = 10.;
const WIDE: f32 = 144.;
/// By `Lens`.
const LENSES: [&str; 11] = ["off", "stuff", "part", "heat", "bonds", "worn", "hangs", "charge", "wet", "whose",
    "load"];

/// A button for a finger.
const BUTTON: (f32, f32) = (33., 18.);
/// How many of them stand side by side: on a low screen as many as keep the panel off the stick, on a narrow one as few as
/// keep it off the crosshair.
fn across(ctx: &Ctx, p: &Panel) -> usize { if p.bench.is_some() && ctx.w >= 460. { 5 } else { 4 } }
pub(crate) fn wide(ctx: &Ctx, p: &Panel, touch: bool) -> f32 { if touch { 12. + across(ctx, p) as f32 * BUTTON.0 } else { WIDE } }

/// A low screen has the lantern close under the panel, and fingers need the room: there the counts of the world only show
/// while there is nothing else to look at.
fn short(ctx: &Ctx, touch: bool) -> bool { touch || ctx.h < 300. }
/// What fingers can press, in the order it stands there.
fn tools(p: &Panel) -> &'static [Tool] { if p.bench.is_some() { &Tool::ALL } else { &Tool::ALL[..2] } }

/// Where it goes: down the left side under `y`, or, on a tall screen, in the corner over the strip.
pub(crate) fn place(ctx: &Ctx, p: &Panel, y: f32, touch: bool) -> R {
    let foot = if touch { tools(p).len().div_ceil(across(ctx, p)) as f32 * BUTTON.1 } else if p.bench.is_some() { 7. * ROW } else { ROW };
    let h = 7. * ROW + 15. + foot + if short(ctx, touch) { 0. } else { 2. * ROW + 5. };
    let y = if ctx.w < 460. { ctx.h - strip(ctx.w) - h - if touch { 88. } else { 4. } } else { y };
    r(6., y, wide(ctx, p, touch), h)
}
/// Where each button is. The last, which does it, takes the room that is left.
pub(crate) fn buttons(ctx: &Ctx, p: &Panel, y: f32) -> impl Iterator<Item = (Tool, R)> {
    let (b, n) = (place(ctx, p, y, true), across(ctx, p));
    let all = tools(p);
    let top = b.bottom() - 5. - all.len().div_ceil(n) as f32 * BUTTON.1;
    all.iter().enumerate().map(move |(i, t)| {
        let (x, y) = (b.x + 6. + (i % n) as f32 * BUTTON.0, top + (i / n) as f32 * BUTTON.1);
        (*t, r(x, y, if *t == Tool::Do { b.right() - 6. - x } else { BUTTON.0 }, BUTTON.1))
    })
}
/// The way in for a finger, while it is shut.
pub(crate) fn way_in(y: f32) -> R { r(6., y, BUTTON.0 + 6., BUTTON.1 + 2.) }
pub(crate) fn draw_way_in(pen: &mut Pen, y: f32) { face(pen, way_in(y), "look", false); }
fn face(pen: &mut Pen, at: R, name: &str, on: bool) {
    let b = r(at.x, at.y, at.w - 1., at.h - 1.);
    pen.nine(if on { Nine::ButtonOn } else { Nine::Button }, b, WHITE);
    if pen.contrast { pen.rect(b.inset(2.), INK); }
    pen.line(b, Al::Mid, name, if on { PALE } else { TEXT }, On::Shade);
}

pub(crate) fn draw(ctx: &Ctx, w: &World, pen: &mut Pen, p: &Panel, y: f32, touch: bool) {
    let b = place(ctx, p, y, touch);
    pen.nine(Nine::Belt, b, WHITE);
    if pen.contrast { pen.rect(b.inset(3.), INK); }
    let mut room = b.pad(6., 5.);
    let mut look = room.top(7. * ROW);
    let page = p.bench.as_ref().filter(|k| !(k.sheet.rows.is_empty() && k.sheet.text.is_empty()));
    match (page, &p.look) { (Some(k), l) => leaf(pen, &mut look, k, l.as_ref()), (_, Some(l)) => seen(pen, &mut look, l, p.inside), _ => { pen.line(look.top(ROW), Al::Left, "Nothing in reach", DIM, On::Shade); } }

    let counts = |pen: &mut Pen, room: &mut R| {
        seam(pen, room);
        pair(pen, room.top(ROW), &format!("grains {}", w.grains.len()), &format!("pools {}", w.pools.cells.len()), DIM);
        pair(pen, room.top(ROW), &format!("fires {}, lost {}", w.fires.len(), w.lost.len()), &format!("{:.2} ms", p.work.min(999.)), DIM);
    };
    if !short(ctx, touch) { counts(pen, &mut room); } else if p.look.is_none() && page.is_none() { counts(pen, &mut look); }
    let slow = |k: &Bench| if k.slow > 1 { format!("speed 1/{}", k.slow) } else { "full speed".into() };
    if touch {
        for (t, at) in buttons(ctx, p, y) {
            let k = p.bench.as_ref();
            let name = match t {
                Tool::Panel => "shut".into(), Tool::Lens => if p.lens == Lens::Off { "lens".into() } else { LENSES[p.lens as usize].to_string() },
                Tool::Hold => if k.is_some_and(|k| k.held) { "go on".into() } else { "hold".into() }, Tool::Step => "step".into(), Tool::Over => "over".into(),
                Tool::Slow => match k { Some(k) if k.slow > 1 => format!("1/{}", k.slow), _ => "slow".into() },
                Tool::Back => "back".into(), Tool::Page => "page".into(), Tool::PageBack => "last".into(), Tool::Row => "row".into(), Tool::More => "+".into(), Tool::Less => "-".into(), Tool::Hand => "hand".into(),
                Tool::Do => k.map_or("", |k| if k.sheet.does.is_empty() { "nothing" } else { k.sheet.does }).into(),
            };
            face(pen, at, &name, match t { Tool::Lens => p.lens != Lens::Off, Tool::Hold => k.is_some_and(|k| k.held), Tool::Slow => k.is_some_and(|k| k.slow > 1), Tool::Hand => k.is_some_and(|k| k.hand), _ => false });
        }
        return;
    }

    seam(pen, &mut room);
    let mut keys = |a: Tool, does: &str, c: Tool, too: &str| { let mut at = room.top(ROW); let l = at.left(66.); key(pen, l, a, does); key(pen, at, c, too); };
    keys(Tool::Panel, "shut", Tool::Lens, &format!("lens {}", LENSES[p.lens as usize]));
    let Some(k) = &p.bench else { return };
    keys(Tool::Hold, if k.held { "go on" } else { "hold" }, Tool::Step, "one step");
    keys(Tool::Over, "start over", Tool::Back, &format!("back {:.0} s", k.back));
    keys(Tool::Slow, &slow(k), Tool::Hand, if k.hand { "let go" } else { "in hand" });
    keys(Tool::Page, "page", Tool::PageBack, "last one");
    keys(Tool::Do, if k.sheet.does.is_empty() { "nothing" } else { k.sheet.does }, Tool::Row, "next row");
    keys(Tool::More, "more", Tool::Less, "less");
}

/// A page of the workbench, in seven rows: its name, what can be turned, and then what it has to say or what is looked at.
fn leaf(pen: &mut Pen, at: &mut R, k: &Bench, look: Option<&Look>) {
    let s = &k.sheet;
    pair(pen, at.top(ROW), s.title, &if k.hand { "in hand".into() } else { format!("{} of {}", s.nth.0, s.nth.1) }, GOLD);
    for (i, (name, to)) in s.rows.iter().enumerate() {
        let mut row = at.top(ROW);
        let on = i == s.at;
        if on { pen.rect(r(row.x - 2., row.y, row.w + 4., ROW), fade(GOLD, 0.22)); }
        pen.line(row.left(pen.width(name) + 6.), Al::Left, name, if on { GOLD } else { DIM }, On::Shade);
        pen.line(row, Al::Right, to, if on { PALE } else { TEXT }, On::Shade);
    }
    for t in &s.text {
        let n = pen.lines(t, at.w);
        if n * ROW > at.h { break; }
        let mut to = at.top(n * ROW);
        let mut rows = vec![];
        pen.wrap(t, to.w, |l| rows.push(l));
        for l in rows { pen.line(to.top(ROW), Al::Left, l, TEXT, On::Shade); }
    }
    if s.text.is_empty() && at.h >= 2. * ROW {
        seam(pen, at);
        match look {
            Some(l) => { let what = l.figure.map_or(String::new(), |f| gem_core::why::plain(&f)); pair(pen, at.top(ROW), l.zone.filter(|_| matches!(l.what, What::Mob(_))).map_or(if what.is_empty() { "loose" } else { &what }, |z| ZONES[z as usize]), l.stuff.row().name, TEXT); }
            None => { pen.line(at.top(ROW), Al::Left, "Nothing in reach", DIM, On::Shade); }
        }
    }
}

/// The thing itself, in seven rows or fewer.
fn seen(pen: &mut Pen, at: &mut R, l: &Look, inside: Option<&str>) {
    let whose = l.figure.map_or(String::new(), |f| gem_core::why::title(&f));
    let name = match l.what { What::Mob(_) | What::Prop(_) => match inside { Some(s) => format!("{whose} of {s}"), None => whose }, What::Lost(_) => format!("{whose}, lost"), What::Grain => "Loose grain".into(), What::Pool => "Pool".into() };
    pair(pen, at.top(ROW), &name, &format!("{:.1} off", l.far), GOLD);
    let k = l.stuff.row();
    let felt = if l.brittle { format!("{}, brittle", k.name) } else if (l.degrees - AIR).abs() >= 3. { format!("{}, {:.0} C", k.name, l.degrees) } else { k.name.into() };
    pair(pen, at.top(ROW), &felt, &format!("edge {} ball {}", k.edge, k.ball), PALE);
    if let Some(z) = l.zone {
        pair(pen, at.top(ROW), &format!("{}, {}", ZONES[z as usize], if l.worn { "worn" } else { "own" }), &format!("held {}/{}", l.held_by.0, l.held_by.1), TEXT);
        let mut row = at.top(ROW);
        gauge(pen, row.foot_right(38.), "", l.left.0 as f32 / l.left.1.max(1) as f32, TEXT);
        pen.line(row, Al::Left, &format!("left {}/{}", l.left.0, l.left.1), TEXT, On::Shade);
    }
    let mut bars = vec![("heat", l.heat, ORANGE)];
    match l.what { What::Mob(_) => bars.push(("armour", l.armour, BLUE)), What::Prop(_) if inside.is_some() => bars.push(("inside", l.deep, TEAL)), What::Pool => bars.push(("deep", l.deep, TEAL)), _ => {} }
    bars.extend(l.able.iter().map(|(c, k)| (c.name(), *k, if *k < 0.33 { RED } else { GOLD })));
    // Three rows of them fit. What goes is what a hand can do bare, which its grip half says already.
    bars.truncate(6);
    for two in bars.chunks(2) {
        let mut row = at.top(ROW);
        for (name, k, c) in two { let half = row.left(66.); gauge(pen, half, name, *k, *c); }
    }
}
/// A name and how much of it there is.
fn gauge(pen: &mut Pen, mut at: R, name: &str, k: f32, c: Color) {
    if !name.is_empty() { pen.line(at.left(34.), Al::Left, name, TEXT, On::Shade); }
    bar(pen, r(at.x, at.y + 3., at.w - 4., 5.), k, c);
}
fn pair(pen: &mut Pen, mut at: R, a: &str, b: &str, c: Color) {
    let w = pen.width(b);
    pen.line(at.foot_right(w), Al::Right, b, DIM, On::Shade);
    pen.line(at, Al::Left, a, c, On::Shade);
}
fn key(pen: &mut Pen, mut at: R, t: Tool, does: &str) {
    let (n, shift) = t.key();
    // Shift goes with the key it stands beside.
    pen.line(at.left(if shift { 26. } else { 14. }), Al::Left, &if shift { "Shift".into() } else { format!("F{n}") }, GOLD, On::Shade);
    pen.line(at, Al::Left, does, TEXT, On::Shade);
}
fn seam(pen: &mut Pen, room: &mut R) { let s = room.top(5.); pen.rect(r(s.x, s.y + 2., s.w, 1.), fade(DIM, 0.4)); }
