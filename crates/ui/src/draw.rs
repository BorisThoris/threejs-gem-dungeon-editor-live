//! The pen: everything that becomes a quad goes through here, on whole pixels, clipped and measured.

use crate::icons::Icon;
use crate::sheet::{Cut, Face, Nine, Sheet};
use crate::{Quad, Tex};
use gem_art::Rect;

pub type Color = [u8; 4];
pub const INK: Color = [11, 9, 13, 255];
pub const TEXT: Color = [228, 214, 184, 255];
pub const DIM: Color = [158, 142, 122, 255];
pub const FAINT: Color = [104, 94, 96, 255];
pub const GOLD: Color = [240, 188, 88, 255];
pub const PALE: Color = [255, 232, 176, 255];
pub const RED: Color = [240, 104, 92, 255];
pub const TEAL: Color = [116, 222, 208, 255];
pub const VIOLET: Color = [196, 150, 238, 255];
pub const BLUE: Color = [164, 214, 244, 255];
pub const ORANGE: Color = [250, 156, 70, 255];
pub const BROWN: Color = [64, 44, 34, 255];
pub const WHITE: Color = [255; 4];
pub fn fade(c: Color, a: f32) -> Color { [c[0], c[1], c[2], (c[3] as f32 * a.clamp(0., 1.)) as u8] }

/// Quick out, slow in.
pub fn ease(t: f32) -> f32 { let t = 1. - t.clamp(0., 1.); 1. - t * t * t }
pub fn smooth(t: f32) -> f32 { let t = t.clamp(0., 1.); t * t * (3. - 2. * t) }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub const fn r(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
impl R {
    pub fn right(self) -> f32 { self.x + self.w }
    pub fn bottom(self) -> f32 { self.y + self.h }
    pub fn mid(self) -> (f32, f32) { (self.x + self.w / 2., self.y + self.h / 2.) }
    pub fn inset(self, n: f32) -> R { r(self.x + n, self.y + n, self.w - 2. * n, self.h - 2. * n) }
    pub fn pad(self, x: f32, y: f32) -> R { r(self.x + x, self.y + y, self.w - 2. * x, self.h - 2. * y) }
    pub fn moved(self, x: f32, y: f32) -> R { r(self.x + x, self.y + y, self.w, self.h) }
    pub fn has(self, p: (f32, f32)) -> bool { p.0 >= self.x && p.1 >= self.y && p.0 < self.right() && p.1 < self.bottom() }
    /// Takes a strip off the top and leaves the rest in `self`.
    pub fn top(&mut self, h: f32) -> R { let s = r(self.x, self.y, self.w, h); self.y += h; self.h -= h; s }
    pub fn foot(&mut self, h: f32) -> R { self.h -= h; r(self.x, self.bottom(), self.w, h) }
    pub fn foot_right(&mut self, w: f32) -> R { self.w -= w; r(self.right(), self.y, w, self.h) }
    pub fn left(&mut self, w: f32) -> R { let s = r(self.x, self.y, w, self.h); self.x += w; self.w -= w; s }
    pub fn and(self, o: R) -> R { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); r(x, y, (self.right().min(o.right()) - x).max(0.), (self.bottom().min(o.bottom()) - y).max(0.)) }
    /// A box of this size in the middle.
    pub fn center(self, w: f32, h: f32) -> R { r((self.x + (self.w - w) / 2.).round(), (self.y + (self.h - h) / 2.).round(), w, h) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Al { Left, Mid, Right }
/// How a line of text is laid on what is behind it: bare, with a shadow, with an edge all round for use over the game, or on a
/// dark strip of its own as well, which reads over anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum On { Bare, Shade, World, Strip }

/// Pixels from one line of reading text to the next.
pub const LINE: f32 = 11.;

pub struct Pen<'a> {
    pub out: &'a mut Vec<Quad>, pub sheet: &'static Sheet, pub clip: Option<R>, pub alpha: f32, pub dx: f32, pub dy: f32,
    pub contrast: bool, /// Whose buttons are drawn: with two at one screen it may change between them.
    pub pad: crate::PadKind,
    #[cfg(any(test, feature = "diagnostics"))] pub log: Log,
}
/// What the layout test looks at: every line of text, where it was drawn, on which layer, and anything that did not fit.
#[cfg(any(test, feature = "diagnostics"))]
#[derive(Default)]
pub struct Log { pub faults: Vec<String>, pub lines: Vec<(R, u32, String)>, pub layer: u32 }

impl<'a> Pen<'a> {
    pub fn new(out: &'a mut Vec<Quad>, contrast: bool) -> Pen<'a> {
        Pen { out, sheet: Sheet::get(), clip: None, alpha: 1., dx: 0., dy: 0., contrast, pad: Default::default(), #[cfg(any(test, feature = "diagnostics"))] log: Log::default() }
    }
    /// From here on, text may cover what was drawn before.
    pub fn layer(&mut self) { #[cfg(any(test, feature = "diagnostics"))] { self.log.layer += 1; } }

    // ------------------------------------------------------------ quads
    pub fn quad(&mut self, to: R, src: [f32; 4], color: Color, tex: Tex) {
        let color = fade(color, self.alpha);
        let (mut q, mut s) = (r((to.x + self.dx).round(), (to.y + self.dy).round(), to.w, to.h), src);
        if color[3] == 0 || q.w <= 0. || q.h <= 0. { return; }
        if let Some(c) = self.clip {
            let n = q.and(c);
            if n.w <= 0. || n.h <= 0. { return; }
            let (kx, ky) = (s[2] / q.w, s[3] / q.h);
            s = [s[0] + (n.x - q.x) * kx, s[1] + (n.y - q.y) * ky, n.w * kx, n.h * ky];
            q = n;
        }
        self.out.push(Quad { x: q.x, y: q.y, w: q.w, h: q.h, src: s, color, tex });
    }
    /// Hides the whole window, to the last of its pixels: `w` and `h` need not be whole numbers, and a line of the room would show beside them.
    pub fn night(&mut self, w: f32, h: f32) { self.rect(r(0., 0., w.ceil(), h.ceil()), crate::menus::NIGHT); }
    pub fn rect(&mut self, to: R, c: Color) { self.quad(to, [1., 1., 1., 1.], c, Tex::Sheet); }
    pub fn cut(&mut self, c: Cut, x: f32, y: f32, tint: Color) { self.quad(r(x, y, c.w as f32, c.h as f32), c.src(), tint, Tex::Sheet); }
    pub fn cut_to(&mut self, c: Cut, to: R, tint: Color) { self.quad(to, c.src(), tint, Tex::Sheet); }
    /// An icon with its outline; (x, y) is the corner of the picture itself, not of the outline.
    pub fn icon(&mut self, i: Icon, x: f32, y: f32) { self.icon_tint(i, x, y, WHITE); }
    pub fn icon_tint(&mut self, i: Icon, x: f32, y: f32, tint: Color) { let c = self.sheet.icon(i); self.cut(c, x - 1., y - 1., tint); }
    pub fn icon_size(&self, i: Icon) -> (f32, f32) { let c = self.sheet.icon(i); (c.w as f32 - 2., c.h as f32 - 2.) }
    pub fn icon_mid(&mut self, i: Icon, at: R, tint: Color) { let (w, h) = self.icon_size(i); let b = at.center(w, h); self.icon_tint(i, b.x, b.y, tint); }
    /// The whole silhouette in the little rack, including the end of the haft.
    pub fn thumbnail(&mut self, s: Rect, at: R, tint: Color) {
        let (w, h) = (s.w.max(1) as f32, s.h.max(1) as f32);
        let k = (at.w / w).min(at.h / h);
        self.quad(at.center((w * k).round().max(1.), (h * k).round().max(1.)), [s.x as f32, s.y as f32, w, h], tint, Tex::Atlas);
    }
    /// All of it in the middle of a box: one to one where there is room, and smaller where there is not.
    pub fn whole(&mut self, s: Rect, at: R, tint: Color) { if s.w as f32 <= at.w && s.h as f32 <= at.h { self.sprite_mid(s, at, tint) } else { self.thumbnail(s, at, tint) } }
    /// A real sprite, one to one, standing with its anchor at (x, y).
    pub fn sprite(&mut self, s: Rect, x: f32, y: f32, tint: Color) {
        self.quad(r(x - s.ax as f32, y - s.ay as f32, s.w as f32, s.h as f32), [s.x as f32, s.y as f32, s.w as f32, s.h as f32], tint, Tex::Atlas);
    }
    /// The same, doubled, for a figure that is the subject of its card.
    pub fn sprite2(&mut self, s: Rect, x: f32, y: f32, tint: Color) {
        self.quad(r(x - s.ax as f32 * 2., y - s.ay as f32 * 2., s.w as f32 * 2., s.h as f32 * 2.), [s.x as f32, s.y as f32, s.w as f32, s.h as f32], tint, Tex::Atlas);
    }
    /// A real sprite centred in a box, whatever its anchor.
    pub fn sprite_mid(&mut self, s: Rect, at: R, tint: Color) {
        let b = at.center(s.w as f32, s.h as f32);
        self.quad(b, [s.x as f32, s.y as f32, s.w as f32, s.h as f32], tint, Tex::Atlas);
    }
    pub fn nine(&mut self, n: Nine, to: R, tint: Color) {
        let (c, k) = self.sheet.nine(n);
        let to = r(to.x.round(), to.y.round(), to.w.round(), to.h.round());
        let [sx, sy, sw, sh] = c.src();
        let (kx, ky) = (k.min((to.w / 2.).floor()), k.min((to.h / 2.).floor()));
        let xs = [(to.x, kx, sx, kx), (to.x + kx, to.w - 2. * kx, sx + k, sw - 2. * k), (to.right() - kx, kx, sx + sw - kx, kx)];
        let ys = [(to.y, ky, sy, ky), (to.y + ky, to.h - 2. * ky, sy + k, sh - 2. * k), (to.bottom() - ky, ky, sy + sh - ky, ky)];
        for y in ys { for x in xs { self.quad(r(x.0, y.0, x.1, y.1), [x.2, y.2, x.3, y.3], tint, Tex::Sheet); } }
    }
    pub fn panel(&mut self, to: R) {
        self.nine(Nine::Panel, to, WHITE);
        if self.contrast { self.rect(to.inset(5.), INK); }
    }
    pub fn rule(&mut self, x: f32, y: f32, w: f32) {
        // A gold hairline that thins towards its ends, with a stud in the middle.
        let m = (w / 2.).floor();
        self.cut_to(self.sheet.fade_h_back, r(x, y, m, 1.), fade(GOLD, 0.7));
        self.cut_to(self.sheet.fade_h, r(x + m, y, m, 1.), fade(GOLD, 0.7));
        self.icon(Icon::Dot, x + m - 1., y - 1.);
    }

    // ------------------------------------------------------------ text
    fn face(&self, title: bool) -> &'static Face { if title { &self.sheet.title } else { &self.sheet.body } }
    pub fn measure(&self, title: bool, s: &str) -> f32 {
        let f = self.face(title);
        let mut it = s.chars().peekable();
        let mut w = 0.;
        while let Some(c) = it.next() { w += f.advance(c, it.peek().copied()); }
        if w > 0. { w - f.gap as f32 } else { 0. }
    }
    /// The same in a face that is named.
    pub fn long(&self, f: &Face, s: &str) -> f32 { let mut it = s.chars().peekable(); let mut w = 0.; while let Some(c) = it.next() { w += f.advance(c, it.peek().copied()); } if w > 0. { w - f.gap as f32 } else { 0. } }
    /// A line of what somebody says, each letter as much out of its place as `off` tells.
    pub fn letters(&mut self, f: &'static Face, (x, y): (f32, f32), s: &str, c: Color, off: impl Fn(usize) -> f32) {
        let c = self.legible(c);
        for edge in [true, false] {
            let (mut px, mut it) = (x, s.chars().enumerate().peekable());
            while let Some((i, ch)) = it.next() {
                let g = f.glyph(ch);
                if g.w > 0 { if edge { self.cut(g.edge, px - 1., y - 1. + off(i), fade(INK, 0.9 * c[3] as f32 / 255.)); } else { self.cut(g.face, px, y + off(i), c); } }
                px += f.advance(ch, it.peek().map(|n| n.1));
            }
        }
        #[cfg(any(test, feature = "diagnostics"))]
        if !s.is_empty() && self.alpha > 0. { self.log.lines.push((r(x, y, self.long(f, s), f.cap as f32), self.log.layer, s.to_string())); }
    }
    pub fn width(&self, s: &str) -> f32 { self.measure(false, s) }
    /// In high contrast every reading colour is lifted towards white until it stands clear of black.
    fn legible(&self, c: Color) -> Color {
        if !self.contrast { return c; }
        let l = 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
        if l < 60. { return c; }
        let t = ((215. - l) / (255. - l)).max(0.);
        [0, 1, 2, 3].map(|i| if i == 3 { c[3] } else { (c[i] as f32 + (255. - c[i] as f32) * t) as u8 })
    }
    fn run(&mut self, title: bool, x: f32, y: f32, s: &str, c: Color, on: On) -> f32 {
        let f = self.face(title);
        let c = self.legible(c);
        let on = if self.contrast && on == On::Shade { On::World } else { on };
        let (x, y) = (x.round(), y.round());
        for pass in 0..2 {
            if pass == 0 && on == On::Bare { continue; }
            let mut px = x;
            let mut it = s.chars().peekable();
            while let Some(ch) = it.next() {
                let g = f.glyph(ch);
                if g.w > 0 {
                    match (pass, on) {
                        (0, On::World) => self.cut(g.edge, px - 1., y - 1., fade(INK, 0.9 * c[3] as f32 / 255.)),
                        (0, _) => self.cut(g.face, px, y + 1., fade(INK, 0.85 * c[3] as f32 / 255.)),
                        _ => self.cut(g.face, px, y, c),
                    }
                }
                px += f.advance(ch, it.peek().copied());
            }
        }
        let w = self.measure(title, s);
        #[cfg(any(test, feature = "diagnostics"))]
        if !s.is_empty() && self.alpha > 0. {
            let mut b = r(x + self.dx, y + self.dy, w, f.cap as f32);
            if let Some(k) = self.clip { b = b.and(k); }
            if b.w > 0. && b.h > 1. { self.log.lines.push((b, self.log.layer, s.to_string())); }
        }
        w
    }
    pub fn text(&mut self, x: f32, y: f32, s: &str, c: Color, on: On) -> f32 { self.run(false, x, y, s, c, on) }
    /// One line inside a box, centred on its height. A line too long for its box is cut with an ellipsis, and the layout
    /// test counts that as a fault.
    pub fn line(&mut self, at: R, al: Al, s: &str, c: Color, on: On) -> f32 { self.fit(false, at, al, s, c, on) }
    pub fn title(&mut self, at: R, al: Al, s: &str, c: Color) -> f32 { self.fit(true, at, al, s, c, On::World) }
    /// The carved face with no edge, for ink on parchment.
    pub fn plain_title(&mut self, at: R, s: &str, c: Color) { self.run(true, at.x, at.y, s, c, On::Bare); }
    fn fit(&mut self, title: bool, at: R, al: Al, s: &str, c: Color, on: On) -> f32 {
        let mut w = self.measure(title, s);
        let mut short = String::new();
        let mut s = s;
        if w > at.w + 0.5 {
            #[cfg(any(test, feature = "diagnostics"))]
            self.log.faults.push(format!("\"{s}\" is {w} wide in a box of {}", at.w));
            short.push_str(s);
            while w > at.w && !short.is_empty() {
                short.pop();
                let end = short.trim_end().len();
                short.truncate(end);
                w = self.measure(title, &short) + if title { 0. } else { 6. };
            }
            if !title { short.push('…'); }
            s = &short;
            w = self.measure(title, s);
        }
        let x = match al { Al::Left => at.x, Al::Mid => at.x + (at.w - w) / 2., Al::Right => at.right() - w };
        let cap = self.face(title).cap as f32;
        let y = (at.y + (at.h - cap) / 2.).floor();
        if on == On::Strip { self.rect(r(x.floor() - 4., y - 2., w + 8., cap + 4.), fade(INK, 0.9)); }
        self.run(title, x.floor(), y, s, c, if on == On::Strip { On::World } else { on });
        w
    }
    /// Breaks text at spaces to fit `w`; a word longer than that is broken where it must be.
    pub fn wrap<'s>(&self, s: &'s str, w: f32, mut each: impl FnMut(&'s str)) -> usize {
        let f = &self.sheet.body;
        let mut n = 0;
        for para in s.split('\n') {
            let (mut start, mut space, mut x) = (0, None::<usize>, 0.);
            let mut it = para.char_indices().peekable();
            while let Some((i, c)) = it.next() {
                if c == ' ' { space = Some(i); }
                let step = f.advance(c, it.peek().map(|n| n.1));
                if c != ' ' && x + step - f.gap as f32 > w && i > start {
                    let (end, next) = match space { Some(k) if k > start => (k, k + 1), _ => (i, i) };
                    each(&para[start..end]);
                    n += 1;
                    (start, space) = (next, None);
                    x = para[start..i].chars().map(|c| f.advance(c, None)).sum();
                }
                x += step;
            }
            each(para[start..].trim_end());
            n += 1;
        }
        n
    }
    pub fn lines(&self, s: &str, w: f32) -> f32 { self.wrap(s, w, |_| {}) as f32 }
    pub fn height(&self, s: &str, w: f32) -> f32 { if s.is_empty() { 0. } else { self.lines(s, w) * LINE } }
    /// Wrapped text from the top of a box. Returns the height used.
    pub fn para(&mut self, at: R, al: Al, s: &str, c: Color, on: On) -> f32 {
        if s.is_empty() { return 0. }
        let mut rows: [&str; 24] = [""; 24];
        let mut n = 0;
        self.wrap(s, at.w, |l| { if n < 24 { rows[n] = l; } n += 1; });
        // Centred lines are evened out, so the last is never a word on its own.
        if al == Al::Mid && n > 1 {
            let (mut lo, mut hi) = ((at.w / 2.).floor(), at.w);
            while hi - lo > 2. { let m = ((lo + hi) / 2.).floor(); if self.wrap(s, m, |_| {}) > n { lo = m; } else { hi = m; } }
            n = 0;
            self.wrap(s, hi, |l| { if n < 24 { rows[n] = l; } n += 1; });
        }
        let room = (((at.h + LINE - 7.) / LINE).floor() as usize).clamp(1, 24);
        #[cfg(any(test, feature = "diagnostics"))]
        if n > room { self.log.faults.push(format!("\"{s}\" needs {n} lines and has {room}")); }
        let wide = rows.iter().take(n.min(room)).map(|l| self.width(l)).fold(0., f32::max);
        if on == On::Strip {
            let x = match al { Al::Left => at.x, Al::Mid => at.x + (at.w - wide) / 2., Al::Right => at.right() - wide };
            self.rect(r(x.floor() - 4., at.y - 1., wide + 9., n.min(room) as f32 * LINE + 1.), fade(INK, 0.9));
        }
        let on = if on == On::Strip { On::World } else { on };
        for (i, l) in rows.iter().take(n.min(room)).enumerate() {
            let w = self.width(l);
            let x = match al { Al::Left => at.x, Al::Mid => at.x + (at.w - w) / 2., Al::Right => at.right() - w };
            self.text(x.floor(), at.y + 1. + i as f32 * LINE, l, c, on);
        }
        n.min(room) as f32 * LINE
    }
}
