//! The stones and signs of the Ether Channel, posed in the same space as the eye.

use crate::camera::Camera;
use crate::ether;
use crate::gpu::Globals;
use crate::grains::{Dot, Grains, OF_FLAME, dot};
use crate::{Frame, Renderer, quality::STEPS};
use gem_core::map::{Floor, Tile};
use gem_core::{View, World};
use gem_matter::{Figure, Part, V, moves, plan, smooth, yaw};
use gem_ui::channel::{PlaneKind, PlaneMark, PlanePicture};
use gem_ui::{Settings, UiFrame};
use std::f32::consts::TAU;
use wgpu::TextureFormat;

const UP: V = V(0., 0., 1.);
const GOLD: [u8; 3] = [255, 202, 109];
const PALE: [u8; 3] = [243, 244, 212];
const WORN: [u8; 3] = [137, 108, 91];
const FAR: f32 = 96.;
const GRAIN: f32 = 1. / 6.;

#[derive(Default)]
pub(crate) struct Plane { pub active: bool, ground: Vec<Dot> }

impl Renderer {
    pub(crate) fn ether_plane(&mut self, w: &World, view: View, alpha: f32, dt: f32, ui: &UiFrame, picture: &PlanePicture, settings: &Settings) -> Result<Frame, String> {
        self.comes_to(true);
        // No hole of the shore that was left opens here.
        self.hole = None;
        if !self.plane.active {
            self.plane.active = true;
            self.cam.forget();
            self.grains.forget();
        }
        let ((sw, sh), (gw, gh), cam) = (self.targets.size, self.targets.grid, &mut self.cam);
        cam.calm = settings.calm;
        cam.follow(w, 0., view, alpha, dt, false);
        cam.eye[2] = crate::camera::mix(w.player.pz, w.player.z, alpha) + w.player.eyes();
        cam.bow_focus(false, dt);
        cam.lens(settings.fov, gw, gh);
        cam.far = FAR;
        self.grains.begin(0., Default::default());
        self.plane.shows(w, &self.cam, picture, if settings.calm { 0. } else { self.time }, settings.flashes, &mut self.grains);
        self.grains.end(&self.gpu, &self.cam, |_, _| 0.);
        self.bare = false;
        let now = ether::Now { world: Some(w), cam: &self.cam, level: &self.level, flame: None, muzzle: None, ui,
            ui_scale: self.fine().1, fine: self.fine().0, calm: settings.calm, weak: settings.touch_controls, struck: &[], broke: &[], dt, alpha };
        self.ether.frame(&self.gpu, &self.targets, &now, &[]);

        self.heavens.frame(&self.gpu, Some(&w.sky), settings.calm);
        self.bytes.clear();
        self.lay_out(ui);
        let grains = self.bytes.len() as u64;
        self.bytes.extend_from_slice(bytemuck::cast_slice(&self.grains.live));
        self.gpu.send_instances(&self.bytes);

        let c3 = |a: [f32; 3], b: f32| [a[0], a[1], a[2], b];
        let cam = &self.cam;
        let globals = Globals {
            eye: c3(cam.eye, self.time), right: c3(cam.right, cam.tan.0), up: c3(cam.up, cam.tan.1), fwd: c3(cam.fwd, cam.far),
            size: [gw as f32, gh as f32, crate::NEAR, STEPS[self.step].rays],
            scr: [self.w as f32, self.h as f32, self.targets.sizes.pixel as f32, self.fine().1],
            out: [matches!(self.format, TextureFormat::Bgra8UnormSrgb | TextureFormat::Rgba8UnormSrgb) as u8 as f32, self.gpu.range, w.floor.w as f32, w.floor.h as f32],
            fine: [sw as f32, sh as f32, self.targets.div.0 as f32, self.targets.div.1 as f32],
            low: [0.96, 1.02, 1.10, 1.], high: [1.01, 1.00, 0.98, 1.20],
            // All the stars are out, turned as they are over the land.
            fill: [0., 0., 0., 1.], air: [0., 0., 0., w.hour() / 24. * TAU],
            clouds: [0., 0., 0., self.scale as f32 / self.dot as f32],
            ..bytemuck::Zeroable::zeroed()
        };
        self.gpu.queue.write_buffer(&self.gpu.globals, 0, bytemuck::bytes_of(&globals));
        let mesh = self.bytes.len() as u64;
        self.show([0, 0, 0, grains, mesh], [0, 0, 0, ui.quads.len() as u32])
    }
}

impl Plane {
    fn shows(&mut self, w: &World, cam: &Camera, picture: &PlanePicture, t: f32, flashes: bool, out: &mut Grains) {
        if self.ground.is_empty() { self.builds(&w.floor); }
        out.live.extend_from_slice(&self.ground);
        for m in &picture.marks {
            if cam.sees([m.x, m.y, 1.45], 2.4) { sign(&mut out.live, cam, m, t, flashes); }
        }
        // The dust never sits at the same depth as the firmament behind it.
        for i in 0..192 {
            let k = i as u32 * 23 + 75;
            let p = V(2. + 30. * chance(k), 2. + 31. * chance(k + 1), -5.3 + 11.5 * chance(k + 2));
            let drift = V(0.20 * (t * 0.21 + i as f32).sin(), 0.14 * (t * 0.17 + i as f32).cos(), 0.20 * (t * 0.36 + i as f32 * 1.7).sin());
            let rgb = if i % 4 == 0 { [242, 171, 90] } else { [117, 184, 209] };
            let p = p + drift;
            out.live.push(dot(p, 0.011 + 0.023 * chance(k + 3), 0, rgb, 117, faces(cam, p), OF_FLAME, 0));
        }
    }

    fn builds(&mut self, f: &Floor) {
        let open = |x: i32, y: i32| (0..f.w).contains(&x) && (0..f.h).contains(&y) && f.tiles[(y * f.w + x) as usize] == Tile::Floor;
        let ground = &mut self.ground;
        for y in 0..f.h { for x in 0..f.w {
            if !open(x, y) { continue; }
            let hash = (y * f.w + x) as u32 * 61;
            let x0 = x as f32;
            let y0 = y as f32;
            let hue = shade([76, 80, 107], 0.91 + 0.20 * chance(hash));
            for h in 0..6 { for k in 0..6 {
                let (u, v) = ((k as f32 + 0.5) * GRAIN, (h as f32 + 0.5) * GRAIN);
                let r = chance(hash + (h * 6 + k + 1) as u32);
                let seam = if h == 0 || k == 0 { 0.68 } else if h == 5 || k == 5 { 1.13 } else { 1. };
                let c = shade(hue, (0.76 + 0.34 * r) * seam);
                let z = f.ground_at(x0 + u, y0 + v) + 0.012 * r;
                ground.push(dot(V(x0 + u, y0 + v, z), 0.167, 0, c, 14, UP, 0, 2));
            } }
            // The metal stitches catch light before the stone ends. The sides recede into fractured faces.
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if open(x + dx, y + dy) { continue; }
                let n = V(dx as f32, dy as f32, 0.);
                let along = V(-n.1, n.0, 0.);
                let middle = V(x0 + 0.5, y0 + 0.5, f.ground_at(x0 + 0.5, y0 + 0.5));
                for k in 0..12 {
                    let u = (k as f32 + 0.5) / 12. - 0.5;
                    let q = middle + along * u + n * 0.37;
                    if k != 3 && k != 8 { ground.push(dot(q + UP * 0.025, 0.093, 0, [134, 117, 95], 66, UP, 0, 1)); }
                }
                let deep = 0.82 + 0.95 * chance(hash + 49);
                for j in 0..8 { for k in 0..7 {
                    let t = (j as f32 + 0.4) / 8.;
                    let u = (k as f32 + 0.5) / 7. - 0.5;
                    let r = chance(hash + 1 + (j * 7 + k) as u32);
                    let q = middle + along * u * (1. - 0.35 * t) + n * (0.482 - t * 0.22) - UP * (t * deep);
                    let c = shade([60, 62, 94], (0.82 + 0.33 * r) * (1. - 0.39 * t));
                    ground.push(dot(q, 0.156 + t * 0.043, 0, c, 10, (n - UP * t * 0.45).norm(), 0, 2));
                } }
            }
        } }
        for y in 7..=27 {
            for x in [15.33, 17.67] {
                for k in 0..5 {
                    let p = V(x, y as f32 + k as f32 * 0.18, 0.032);
                    ground.push(dot(p, 0.118, 0, [124, 122, 129], 42, UP, 0, 1));
                }
            }
        }
        for (x, y, z, size) in [(3.2, 22.8, -1.7, 0.9), (28.4, 23.7, -1.3, 0.78), (4.5, 11., -0.5, 1.05), (28.8, 10.1, -0.8, 0.82), (11.4, 3.6, -0.3, 0.55), (21.9, 3.7, -0.6, 0.65)] {
            rock(ground, V(x, y, z), size);
        }
    }
}

fn chance(k: u32) -> f32 {
    let b = (k ^ 0x85eb_ca6b).wrapping_mul(0x9e37_79b9);
    ((b ^ (b >> 17)).wrapping_mul(0x7feb_352d) >> 8) as f32 / 16_777_216.
}
fn shade(rgb: [u8; 3], light: f32) -> [u8; 3] { rgb.map(|c| (c as f32 * light).clamp(0., 255.) as u8) }
fn faces(cam: &Camera, p: V) -> V { (V(cam.eye[0], cam.eye[1], cam.eye[2]) - p).norm() }

/// The real delver's skin comes apart into light. Nothing in it is taken out of the world.
pub(crate) fn departs(w: &World, cam: &Camera, ground: f32, t: f32, flashes: bool, out: &mut Grains) {
    if t < 0.12 { return; }
    let p = &w.player;
    let mid = V(p.x, p.y, ground);
    let f = gem_core::seen::figure(w.delver);
    let body = gem_core::seen::body(w.delver, p, 0);
    let move_ = moves::Moves { lamp: (p.lamp_up as u8 as f32) * (1. - smooth(0.35, 0.65, t)), ..Default::default() };
    let mut parts = Vec::new();
    moves::stand(f, &move_, &mut parts);
    let turn = yaw(p.face);
    let sky = mid + UP * 3.28 + turn.go(V(0.44, 0.21, 0.));
    let mut grains = |f: Figure, body: &gem_core::ether::Body, parts: &[Part]| {
        let figure = plan(f);
        for (i, (slot, skin)) in figure.slots.iter().zip(&body.skin).enumerate() {
            if !skin.held || slot.core { continue; }
            let Some(part) = parts.get(slot.part as usize) else { continue; };
            let pose = turn.go(part.put(slot.at));
            let at = mid + pose;
            let n = turn.go(part.turn.go(slot.normal));
            let k = i as u32 * 17;
            let start = 0.29 + 0.31 * (pose.2 / figure.size.1).clamp(0., 1.) + chance(k) * 0.13;
            let t = ((t - start) / (1. - start)).clamp(0., 1.);
            if t == 0. {
                out.live.push(dot(at, figure.grain * slot.big, 0, skin.rgb, skin.glow.max(11), n, 0, 3));
                continue;
            }
            if t > 0.88 && chance(k + 1) < smooth(0.88, 1., t) { continue; }
            let a = chance(k + 2) * TAU + t * (2.6 + chance(k + 6) * 3.7);
            let lift = (t * std::f32::consts::PI).sin() * (0.27 + 0.73 * chance(k + 4));
            let drift = V(a.cos() * lift, a.sin() * lift, lift * (0.83 + chance(k + 3) * 1.2));
            let at = at.lerp(sky + V(chance(k + 3) - 0.5, chance(k + 5) - 0.5, chance(k + 9) * 0.5), smooth(0.05, 0.97, t)) + drift;
            let gold = smooth(0., 0.22, t);
            let c = std::array::from_fn(|k| crate::camera::mix(skin.rgb[k] as f32, GOLD[k] as f32, gold) as u8);
            let emitted = ((if flashes { 185. } else { 145. }) * (0.82 + 0.18 * chance(k + 7)) * (1. - 0.45 * smooth(0.72, 1., t))) as u8;
            let side = figure.grain * slot.big * crate::camera::mix(1., 0.51, t);
            out.live.push(dot(at, side, 0, c, emitted, faces(cam, at), OF_FLAME, 0));
        }
    };
    grains(f, &body, &parts);
    if let Some((armour, plates)) = p.gear.plates.as_ref().filter(|(k, _)| *k == Figure::Ironhand) {
        moves::clad(f, &move_, &mut parts);
        grains(*armour, plates, &parts);
    }
}

fn rock(ground: &mut Vec<Dot>, mid: V, size: f32) {
    for j in 0..23 { for k in 0..36 {
        let t = j as f32 / 22.;
        let a = k as f32 / 36. * TAU;
        let n = V(a.cos(), a.sin(), 0.);
        let r = size * (0.2 + 0.75 * (t * std::f32::consts::PI).sin()) * (1. + 0.13 * (a * 3.).sin());
        let at = mid + n * r + UP * (size * (t * 2.7 - 1.35));
        let color = shade([89, 84, 121], 0.65 + 0.50 * chance((j * 36 + k) as u32));
        ground.push(dot(at, size * 0.132, 0, color, 19, (n + UP * (t - 0.5)).norm(), 0, 2));
    } }
}

fn stroke(out: &mut Vec<Dot>, cam: &Camera, p: V, q: V, color: [u8; 3], light: u8, width: f32) {
    let n = ((p - q).len() / (width * 0.67)).ceil() as usize;
    for i in 0..=n.max(1) {
        let at = p.lerp(q, i as f32 / n.max(1) as f32);
        out.push(dot(at, width, 0, color, light, faces(cam, at), OF_FLAME, 0));
    }
}

fn sign(out: &mut Vec<Dot>, cam: &Camera, m: &PlaneMark, t: f32, flashes: bool) {
    let seed = m.seed as u32 ^ (m.seed >> 32) as u32;
    let bob = (t * 1.72 + chance(seed) * TAU).sin() * if t == 0. { 0. } else { 0.070 };
    let mid = V(m.x, m.y, 1.6 + bob);
    let n = V(cam.eye[0] - m.x, cam.eye[1] - m.y, 0.).norm();
    let right = if n.len() > 0.1 { n.cross(UP) } else { V(1., 0., 0.) };
    let at = |x: f32, z: f32| mid + right * x + UP * z;
    let (inner, accent, span) = match m.kind {
        PlaneKind::Home => (GOLD, [115, 214, 223], 1.25),
        PlaneKind::Friends => ([185, 220, 165], [110, 211, 214], 1.12),
        PlaneKind::Public => (GOLD, [212, 155, 227], 1.12),
        PlaneKind::Keeper => ([230, 209, 147], [116, 196, 198], 1.),
        PlaneKind::Market => (GOLD, [231, 154, 185], 1.),
        PlaneKind::Rune => (GOLD, [155, 208, 221], 0.71),
    };
    let (color, dim) = if m.lit { (inner, accent) } else { (WORN, [97, 103, 134]) };
    let glow = if m.lit { if flashes { 184 } else { 143 } } else { 64 };
    let width = if m.selected { 0.067 } else { 0.045 };
    let a = |x, z| at(x * span, z * span);
    let mut draw = |path: &[(f32, f32)]| {
        for pair in path.windows(2) { stroke(out, cam, a(pair[0].0, pair[0].1), a(pair[1].0, pair[1].1), color, glow, width); }
    };
    match m.kind {
        PlaneKind::Home => {
            draw(&[(-0.49, -0.28), (-0.49, 0.11), (0., 0.49), (0.49, 0.11), (0.49, -0.28), (0.18, -0.28), (0.18, 0.04), (-0.18, 0.04), (-0.18, -0.28), (-0.49, -0.28)]);
        }
        PlaneKind::Friends => {
            draw(&[(-0.55, 0.0), (-0.24, 0.33), (0.04, 0.), (-0.24, -0.33), (-0.55, 0.)]);
            draw(&[(-0.04, 0.), (0.24, 0.33), (0.55, 0.), (0.24, -0.33), (-0.04, 0.)]);
        }
        PlaneKind::Public => {
            draw(&[(-0.42, 0.09), (0., 0.39), (0.42, 0.09), (0.34, -0.32), (-0.34, -0.32), (-0.42, 0.09)]);
            draw(&[(-0.36, 0.07), (0.35, 0.07)]);
            draw(&[(0., -0.29), (0., 0.37)]);
        }
        PlaneKind::Keeper => {
            draw(&[(-0.25, 0.21), (0., 0.41), (0.25, 0.21), (0.17, -0.36), (-0.17, -0.36), (-0.25, 0.21), (0.25, 0.21)]);
            draw(&[(-0.10, -0.18), (0.01, 0.06), (0.10, -0.18)]);
        }
        PlaneKind::Market => {
            draw(&[(-0.48, 0.28), (0.48, 0.28)]);
            draw(&[(0., 0.46), (0., -0.36), (-0.18, -0.36), (0.18, -0.36)]);
            for side in [-1., 1.] { draw(&[(side * 0.34, 0.28), (side * 0.17, -0.10), (side * 0.51, -0.10), (side * 0.34, 0.28)]); }
        }
        PlaneKind::Rune => {
            let k = (seed % 3) as f32 * 0.11 - 0.11;
            draw(&[(0., -0.55), (0., 0.52), (-0.4, 0.17 + k), (0.34, -0.15 + k), (0., -0.47)]);
            if seed & 8 != 0 { draw(&[(-0.36, -0.33), (0.35, 0.29)]); }
        }
    }
    let radius = span * (0.79 + if m.selected { 0.10 } else { 0. });
    for i in 0..74 {
        if i % 18 <= 1 { continue; }
        let u = i as f32 / 74. * TAU;
        let p = at(radius * u.cos(), radius * u.sin());
        out.push(dot(p, if m.selected { 0.049 } else { 0.032 }, 0, dim, glow, faces(cam, p), OF_FLAME, 0));
    }
    let floor = V(m.x, m.y, 0.042);
    for i in 0..52 {
        if i % 13 < 2 { continue; }
        let u = i as f32 / 52. * TAU;
        let p = floor + V(u.cos(), u.sin(), 0.) * (0.62 * span);
        out.push(dot(p, 0.060, 0, dim, glow / 2, UP, OF_FLAME, 0));
    }
    if matches!(m.kind, PlaneKind::Rune) { return; }
    // Two tapered wings draw the eye toward the large stations from the other bank.
    for side in [-1., 1.] {
        let top = at(side * 1.07 * span, 0.59 * span) - n * 0.20;
        let base = floor + right * (side * 1.12 * span) - n * 0.20;
        for i in 0..17 { for j in 0..5 {
            let k = (i as f32 + 0.5) / 17.;
            let u = (j as f32 + 0.5) / 5. - 0.5;
            let p = base.lerp(top, k) + right * u * (0.62 - k * 0.44);
            let c = if j == 2 && i > 2 { dim } else { shade([86, 81, 115], 0.77 + 0.23 * k) };
            out.push(dot(p, 0.16, 0, c, if j == 2 { glow / 2 } else { 16 }, faces(cam, p), 0, 1));
        } }
    }
    if m.lit {
        for i in 0..14 {
            let k = i as f32 / 14.;
            let a = i as f32 * 2.399 + t * 0.38 + chance(seed) * TAU;
            let rise = (k + t * 0.13).fract();
            let p = floor + UP * (0.1 + rise * 2.8) + V(a.cos(), a.sin(), 0.) * (0.64 + smooth(0., 1., rise) * 0.38);
            out.push(dot(p, width * 0.61, 0, color, glow, faces(cam, p), OF_FLAME, 0));
        }
    }
    if m.selected {
        let top = at(0., radius + 0.30);
        stroke(out, cam, top + UP * 0.11, top + right * 0.105, PALE, glow, width * 0.61);
        stroke(out, cam, top + right * 0.105, top - UP * 0.11, PALE, glow, width * 0.61);
        stroke(out, cam, top - UP * 0.11, top - right * 0.105, PALE, glow, width * 0.61);
        stroke(out, cam, top - right * 0.105, top + UP * 0.11, PALE, glow, width * 0.61);
    }
}
