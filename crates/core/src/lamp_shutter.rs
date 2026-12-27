//! The street lamp stays on Bram's rounds. Its hood can direct the light towards a turning in the road.

use gem_matter::{Figure, ROAD_HOOD, ROAD_LENS_OFFSET, ROAD_WICK, same::Same};

use crate::{Ev, Light, LightKind, World, map::{Thing, ThingKind}, props::shutter_angle, tuning::road::*};

const CELLAR: i32 = 2;

impl World {
    fn holds_lamp_part(&self, t: &Thing, part: u16) -> bool {
        self.prop(t.id).is_none_or(|p| {
            let slots = &gem_matter::plan(Figure::Lamppost).slots;
            slots.iter().zip(&p.body.skin).any(|(s, grain)| s.part == part && grain.held)
        })
    }

    pub(crate) fn road_wick(&self, t: &Thing) -> bool { self.holds_lamp_part(t, ROAD_WICK) }

    fn shutter_works(&self, t: &Thing) -> bool { self.holds_lamp_part(t, ROAD_HOOD) && self.road_wick(t) }

    fn cellar_bearing(&self, post: &Thing) -> Option<f32> {
        let stair = self.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == CELLAR && !t.gone)?;
        Some((stair.y - post.y).arctangent2(stair.x - post.x))
    }

    pub(crate) fn shutter_line(&self, post: &Thing) -> (String, bool) {
        if !self.shutter_works(post) { return ("The shutter is broken".into(), false); }
        if shutter_angle(post).is_some() { return ("Open the shutter to light the road".into(), true); }
        if self.cellar_bearing(post).is_some() { ("Turn the shutter towards the cellar".into(), true) }
        else { ("The cellar no longer has a stair".into(), false) }
    }

    pub(crate) fn turn_shutter(&mut self, i: usize) {
        let post = &self.floor.things[i];
        if post.gone || !self.shutter_works(post) { return; }
        let (n, angle, line) = if shutter_angle(post).is_some() {
            (0, 0., "The shutter is open to the road.")
        } else {
            let Some(angle) = self.cellar_bearing(post) else { return };
            (CELLAR, angle - post.face - std::f32::consts::FRAC_PI_2, "The shutter faces the cellar.")
        };
        let (x, y) = (post.x, post.y);
        (self.floor.things[i].n, self.floor.things[i].t) = (n, angle);
        // The small iron move needs the same sound as lifting a latch.
        self.emit(Ev::Unbar, x, y, 0.);
        self.say(line);
    }

    pub(crate) fn road_light(&self, post: &Thing) -> Option<Light> {
        if !post.on || !self.road_wick(post) { return None; }
        let (x, y) = (post.x + post.face.cosine() * ROAD_LENS_OFFSET, post.y + post.face.sine() * ROAD_LENS_OFFSET);
        let mut light = Light {
            x, y, h: LIGHT_HEIGHT - self.prop(post.id).map_or(0., |p| p.sunk),
            radius: LIGHT_RADIUS, kind: LightKind::Glass,
        };
        if let Some(a) = shutter_angle(post).filter(|_| self.shutter_works(post)) {
            let a = a + post.face + std::f32::consts::FRAC_PI_2;
            let (to_x, to_y) = (x + a.cosine() * SCREEN_REACH, y + a.sine() * SCREEN_REACH);
            light.radius = SCREEN_RADIUS;
            // Keep the light on this side of any wall put up beside the post.
            let high = self.floor.ground_at(x, y) + light.h;
            let to_ground = self.floor.ground_at(to_x, to_y);
            if high > to_ground && crate::nav::sees(&self.floor, (x, y, high), (to_x, to_y, high), true) {
                (light.x, light.y, light.h) = (to_x, to_y, high - to_ground);
            }
        }
        Some(light)
    }
}
