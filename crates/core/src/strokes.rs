//! A short grip, a long cut and the return. A rising stone is the very piece the head caught.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::{map::{takes_blows, is_alight, ThingKind}, nav, sim::angle_gap, tuning::shields::SHOVES};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hit { Piece(u32), Prop(usize), Body(u32) }
type Contact = (f32, Hit, f32, Option<crate::contact::Touch>);

#[path = "strokes/can.rs"]
mod can;
#[path = "strokes/heaves.rs"]
mod heaves;


impl World {
    /// A purchase does not follow a piece through a door or round a bend.
    fn purchase(&self, id: u32) -> Option<usize> {
        let p = &self.player;
        self.lost.iter().position(|l| l.id == id && l.shard.as_ref().is_some_and(|s| !s.rooted && s.tie.is_none() && s.hinge_free() && s.moored == 0 && s.goods.is_none() &&
            (l.at.0 - p.x).hypotenuse(l.at.1 - p.y) <= stroke(p.weapon).2 + p.gear.purchase_reach(p.weapon) + s.far() && nav::clear(&self.floor, p.x, p.y, l.at.0, l.at.1, false)))
    }
    pub(super) fn turn_piece(&mut self, push: bool) {
        let id = self.player.arms.anchor;
        self.player.arms.wedged = false;
        let Some(k) = self.purchase(id) else { return self.say("The head comes free."); };
        let (x, y, w) = (self.player.x, self.player.y, self.player.weapon);
        let lever = self.player_heft() * self.player.gear.leverage(w);
        let l = &mut self.lost[k];
        let s = l.shard.as_mut().unwrap();
        let scale = (lever / s.mass.larger(1.)).sqrt().smaller(1.);
        let a = (l.at.1 - y).arctangent2(l.at.0 - x);
        let pull = !push && self.player.arm_can().hooks;
        let along = if push { SWAT } else if pull { -LIFT } else { NEAR };
        let rise = if push || pull { BRACE } else { LIFT };
        let (sn, c) = a.sine_cosine();
        l.v = V(along * c, along * sn, rise) * scale;
        l.spin = V(-sn, c, 0.) * (if pull { -SWAT } else { SWAT } * scale);
        l.rests = false; l.t = 0.; s.wakes();
        self.shard_theirs(k);
        self.player.ready_at = self.time + LEVER;
        self.player.kick_at = self.player.kick_at.larger(self.player.ready_at);
        self.events.push(Event::swing(self.seated(), x, y, w, false, true));
        self.noise(x, y, self.player.working_arm().noise, true);
    }
    fn head_holds(&mut self, id: u32) -> bool {
        if self.purchase(id).is_none() { return false; }
        self.player.arms.wedged = true;
        self.player.arms.anchor = id;
        self.say("The head holds. Attack to lever it. Kick to send it on.");
        true
    }
    /// Where the leading face of a blow meets each surface, nearest first. A solid catches the rest of the blow.
    fn reaches(&self, reach: f32, arc: f32) -> Vec<(f32, Hit, f32)> {
        let p = &self.player;
        let mut hits = vec![];
        let eye = p.z + p.eyes();
        let lines = self.floor.things.iter().any(|t| !t.gone && t.kind == ThingKind::Line) && p.arm_can().lines;
        let mut test = |x: f32, y: f32, z: f32, r: f32, hit: Hit| {
            let (dx, dy) = (x - p.x, y - p.y);
            let d = dx.hypotenuse(dy);
            let a = dy.arctangent2(dx);
            let off = angle_gap(a, p.face);
            let half = (r / d.larger(r)).arcsine();
            if off > arc + half { return; }
            let ray = if off <= arc { a } else { p.face + (a - p.face).sine().signum() * arc };
            let delta = angle_gap(a, ray);
            let near = (d * delta.cosine() - (r*r - (d*delta.sine()).raised(2)).larger(0.).sqrt()).larger(0.);
            let up = eye + self.sim.pitch.tangent() * near;
            if near > reach || (up < z - NEAR || up > z + LOFT) && self.floor.tall { return; }
            if nav::ray(&self.floor, p.x, p.y, ray, near) + STEP < near { return; }
            if crate::masonry::stops(&self.floor, p.x, p.y, eye, self.sim.pitch.tangent(), ray, near).is_some_and(|b| b.0 + STEP < near) { return; }
            hits.push((near, hit, ray));
        };
        for m in self.mobs.iter().filter(|m| m.fightable()) { test(m.x, m.y, m.z + m.h, m.girth(), Hit::Body(m.id)); }
        for t in self.floor.things.iter().filter(|t| !t.gone && (takes_blows(t.kind) || is_alight(t) || t.kind == ThingKind::Line && lines)) { test(t.x, t.y, self.floor.foot_of(t), WIDE, Hit::Prop(t.id)); }
        // Sweep the haft as well as the tip. A piece can meet several samples, but can stop this blow only once.
        if !self.lost.is_empty() {
            for j in 0..=STEPS {
                let ray = p.face + (2. * j as f32 / STEPS as f32 - 1.) * arc;
                if let Some(hit) = self.shard_ahead(ray, reach) { hits.push((hit.along, Hit::Piece(self.lost[hit.piece].id), ray)); }
            }
        }
        hits.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        hits
    }
    /// Reorder the narrow thrust by its actual contact with each standing body or prop.
    fn thrust_hits(&mut self, reach: f32, arc: f32, point: &mut crate::contact::Point) -> Vec<Contact> {
        let (x, y, z) = (self.player.x, self.player.y, self.player.z);
        let mut hits = self.reaches(reach, arc).into_iter().map(|(d, hit, a)| (d, hit, a, None)).collect::<Vec<_>>();
        let mobs = std::mem::take(&mut self.mobs);
        *point = self.sighted_thrust(*point, reach, &mobs);
        // Build both lists before filtering. The centre of a body need not lie on the thrust.
        let mut aimed = Vec::new();
        let mut tested = Vec::new();
        for m in mobs.iter().filter(|m| m.fightable() && World::met_by_grain(m)) {
            let hit = Hit::Body(m.id);
            tested.push(hit);
            if let Some(touch) = self.thrust_body(*point, m, reach, crate::tuning::contact::END * 0.5) { aimed.push((hit, touch)); }
        }
        let mut pose = std::mem::take(&mut self.sim.pose);
        for t in self.floor.things.iter().filter(|t| t.solid && !t.gone && (t.x - x).hypotenuse(t.y - y) <= reach + WIDE) {
            if let Some(touch) = self.thrust_prop(*point, t.id, &mut pose) {
                let hit = Hit::Prop(t.id);
                tested.push(hit);
                if let Some(touch) = touch { aimed.push((hit, touch)); }
            }
        }
        hits.retain(|(_, hit, _, _)| !tested.contains(hit));
        let exact = |hit, touch: crate::contact::Touch| {
            let a = touch.way.1.arctangent2(touch.way.0);
            let d = point.distance(&touch);
            let slope = touch.way.2 / touch.way.0.hypotenuse(touch.way.1).larger(1e-4);
            let eye = if self.floor.tall { point.height() } else { z + point.height() };
            if nav::ray(&self.floor, x, y, a, d) + STEP < d
                || crate::masonry::stops(&self.floor, x, y, eye, slope, a, d).is_some_and(|b| b.0 + STEP < d) { return None; }
            Some((d, hit, a, Some(touch)))
        };
        hits.extend(aimed.into_iter().filter_map(|(hit, touch)| exact(hit, touch)));
        self.mobs = mobs;
        self.sim.pose = pose;
        hits.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        hits
    }

    /// Sample the actual blade at each modeled body or prop. A farther edge of the same sweep can land first.
    fn sweep_hits(&mut self, reach: f32, arc: f32) -> Vec<Contact> {
        let (x, y) = (self.player.x, self.player.y);
        // The arm goes along with the edge. Whoever stands in that last stretch is asked grain by grain, and nothing else is.
        let mut hits = self.reaches(reach + crate::tuning::contact::GIVES, arc);
        hits.retain(|(d, hit, _)| *d <= reach || matches!(hit, Hit::Body(id) if self.mobs.iter().any(|m| m.id == *id && World::met_by_grain(m))));
        let exact = |hit, touch: crate::contact::Touch| {
            let (dx, dy) = (touch.at.0 - x, touch.at.1 - y);
            (dx.hypotenuse(dy), hit, dy.arctangent2(dx), Some(touch))
        };
        let props = self.sweep_furniture(reach, arc);
        let mobs = std::mem::take(&mut self.mobs);
        // A body on its side may touch the weapon before its centre comes into reach.
        let posed: Vec<_> = mobs.iter().filter(|m| m.fightable() && m.posed_contact() && Self::met_by_grain(m)).collect();
        hits.retain(|(_, hit, _)| match hit {
            Hit::Prop(i) => !self.edge_prop(&self.floor.things[*i]),
            Hit::Body(id) => !posed.iter().any(|m| m.id == *id),
            _ => true,
        });
        let mut hits: Vec<_> = hits.into_iter().filter_map(|(d, hit, a)| {
            if let Hit::Body(id) = hit {
                let m = mobs.iter().find(|m| m.id == id)?;
                if let Some(touch) = self.touch_of(m, reach) {
                    let t = touch?;
                    return (!self.behind_cover(m, Some(&t))).then(|| (d > reach, exact(hit, t)));
                }
            }
            Some((false, (d, hit, a, None)))
        }).collect();
        hits.extend(posed.into_iter().filter_map(|m| {
            if !self.in_reach(m, reach, arc.to_degrees()) { return None; }
            let t = self.touch_of(m, reach)??;
            (!self.behind_cover(m, Some(&t))).then(|| (!self.long_enough(m, reach), exact(Hit::Body(m.id), t)))
        }));
        self.mobs = mobs;
        hits.extend(props.into_iter().map(|(i, t)| (false, exact(Hit::Prop(i), t))));
        let when = |hit: &Contact| hit.3.map_or(crate::contact::LANDS, |t| t.when);
        // A tall one behind is met first by what comes from above, but the blow was for the one in front.
        hits.sort_by(|(p, a), (q, b)| p.cmp(q).then(when(a).against(&when(b))).then(a.0.against(&b.0)).then(a.1.cmp(&b.1)));
        hits.into_iter().map(|(_, hit)| hit).collect()
    }

    pub(crate) fn weapon_stroke(&mut self) {
        let p = &self.player;
        let (w, heavy, x, y, face, quick, z) = (p.weapon, p.arms.special(), p.x, p.y, p.face, p.arms.quick, p.z);
        let can = p.arm_can();
        let charged = p.arms.charged();
        let fells = p.fells();
        let charge_room = if charged && !fells { charge(p.gear.like(w)).room } else { 1 };
        let (reach, arc, damage) = p.stroke_span();
        let (reach, mut left) = self.with_what_is_left(reach, damage + self.cuts());
        let high = heavy && can.raised;
        self.events.push(Event::swing(self.seated(), x, y, w, charged, false));
        self.noise(x, y, self.player.working_arm().noise, true);
        if self.shears_line(reach) { return; }
        if (high || fells) && self.floor.roof_over(x, y, z) - z < LOFT {
            self.meets_surface(self.floor.faced(self.floor.idx(x, y)));
            self.say("The ceiling catches the rise."); self.noise(x, y, crate::tuning::noise::HIT, true); return;
        }
        let linked = follow(w, self.player.arms.beat);
        let point = self.player.points_first();
        if !point && self.catches_swing(arc) { return; }
        let sweep = (linked.is_some() || charge_room > 1) && !point;
        let cleaves = heavy && can.cleaves;
        let wheel = can.hammers && self.player.arms.beat == 3;
        let mut room = linked.map_or(charge_room, |q| q.6);
        let mut blocked: Vec<(f32, f32)> = Vec::new();
        self.sim.swing_tilt = if quick { NEAR } else if high || fells { -BRACE } else { -NEAR };
        self.bare();
        let lit = self.blade_sears();
        let brace = heavy && can.braces && self.player.vz == 0. && self.player.vx.hypotenuse(self.player.vy) <= STAND && !self.soaked_at(x, y);
        let (mut contact, mut body) = (None, false);
        // What is no body is heard as far as ever.
        let (mut heard, mut thing) = (0f32, false);
        let mut catch = false;
        // What the head has left of its speed after everybody it has sent off.
        let mut pace = 1f32;
        let old = self.lost.len();
        let mut aim = self.thrust_point(reach);
        let follows_edge = aim.is_none() && self.sweeps().is_some();
        let mut hits = if let Some(ref mut aim) = aim { self.thrust_hits(reach, arc.to_radians(), aim) }
            else if follows_edge { self.sweep_hits(reach, arc.to_radians()) }
            else { self.reaches(reach, arc.to_radians()).into_iter().map(|(d, hit, a)| (d, hit, a, None)).collect() };
        if sweep {
            let mut seen = Vec::new();
            hits.retain(|&(_, target, _, _)| {
                if seen.contains(&target) { return false; }
                seen.push(target);
                true
            });
        }
        let down = self.floor_ahead(reach).map(|(a,b)| (a - x).hypotenuse(b - y));
        for (d, hit, a, exact) in hits {
            if sweep && blocked.iter().any(|&(ray, width)| angle_gap(ray, a) <= width) { continue; }
            if exact.is_none() && down.is_some_and(|f| f + STEP < d) {
                if aim.is_none() && !follows_edge { break; }
                continue;
            }
            let at = exact.map_or_else(|| (x + a.cosine() * d, y + a.sine() * d), |t| (t.at.0, t.at.1));
            let before = contact;
            contact.get_or_insert(at);
            let close = d < WIDE && (can.far || can.hammers);
            let damage = if close { 1 } else { left };
            match hit {
                Hit::Piece(id) => {
                    thing = true;
                    if heavy && can.holds && self.head_holds(id) { catch = true; break; }
                    if let Some(k) = self.lost.iter().position(|l| l.id == id) { let cut = self.aimed(a, point); self.shard_cut(k, damage, a, cut, None); }
                    if sweep { blocked.push((a, (WIDE / (d + WIDE)).arcsine())); continue; }
                    break;
                }
                Hit::Prop(i) => {
                    let t = &self.floor.things[i];
                    let (fire, z) = (is_alight(t), self.floor.foot_of(t));
                    if t.kind == ThingKind::Line && heavy && can.far { self.tug_chain(i); break; }
                    // Aimed at what bears a flame, it cuts that. At any other height it goes through the fire, and that stops nothing.
                    if fire && !self.below_flame(i, (t.x - x).hypotenuse(t.y - y)) { contact = before; self.light_blade(0.8); continue; }
                    if let (Some(p), Some(t)) = (aim, exact) { self.follows_point(p, &t); }
                    let cut = match (aim, exact) {
                        (Some(p), Some(_)) => p.cut(if self.floor.tall { z } else { 0. }),
                        (None, Some(t)) => self.edge_cut(z, &t),
                        _ => self.aimed_at(a, point, z),
                    };
                    self.lets_out();
                    thing = true;
                    self.chip_by_hand(i, damage, a, cut);
                    // From overhead it is driven down where it stands.
                    if !high && !fells && !fire { self.heaves_thing(i, a, d); }
                    if sweep {
                        if !self.floor.things[i].gone {
                            if follows_edge && exact.is_some() {
                                self.checks_prop(i);
                                // One charged cut ends in what stands. A turn of a chain goes on past it on its other side.
                                if linked.is_none() { break; }
                            }
                            blocked.push((a, (WIDE / (d + WIDE)).arcsine()));
                        }
                        continue;
                    }
                    if aim.is_some() || !self.floor.things[i].gone || !cleaves { self.checks_prop(i); break; }
                    left -= CLEAVE_COST;
                }
                Hit::Body(id) => {
                    let mut mobs = std::mem::take(&mut self.mobs);
                    let Some(m) = mobs.iter_mut().find(|m| m.id == id && m.fightable()) else { contact = before; self.mobs = mobs; continue };
                    if charged && !point && exact.is_none() && self.behind_cover(m, None) {
                        contact = before;
                        self.mobs = mobs;
                        continue;
                    }
                    let touch = exact;
                    body = true;
                    let guarded = m.guards();
                    let pull = heavy && can.drags && !close;
                    let incoming = ((m.px - m.x) * a.cosine() + (m.py - m.y) * a.sine()) / DT;
                    let receive = brace && !close && incoming >= RECEIVE;
                    let damage = if receive { damage + (incoming / RECEIVE).smaller(RECEIVE_MAX) as i32 } else { damage };
                    let force = if wheel { HAMMER_THROW } else if pull { -BRACE } else if receive || can.blunt && !close { BRACE } else { RECOVER };
                    let cut = if let (Some(p), Some(t)) = (aim, exact) {
                        self.follows_point(p, &t);
                        p.cut(if self.floor.tall { m.z } else { 0. })
                    }
                        else { touch.as_ref().map_or_else(|| self.aimed_at(if point { face } else { a }, point, m.z), |t| self.cuts_from(m, t)) };
                    // The wheel carries them out with the head even if the blow kills them.
                    // Give it the first step here and leave the rest to the fall.
                    let step = if sweep && self.player.arms.beat == 3 && !guarded { (crate::tuning::tumble::BACKS * DT).smaller(force) } else { 0. };
                    if step > 0. { self.mob_slides(m, a.cosine() * step, a.sine() * step, 0.3, false); }
                    self.sim.touch = touch;
                    let met = self.met(m, damage, &cut);
                    let feels = met.force;
                    let first = self.events.len();
                    // What pulls sends nobody off, and neither does the haft.
                    let thrown = if pull || close { None } else { self.blow_throws(m, a, pace) };
                    let slips = m.slips;
                    let push = thrown.map_or(force - step, |t| force.larger(crate::kick::carries(t.0)));
                    self.wound_melee(m, damage, a, push, cut);
                    if let Some((speed, kept, holds)) = thrown {
                        pace *= kept;
                        if !m.laid_low() { self.flung_after_wound(m, a, speed, cut, slips, false, holds); }
                    }
                    let stopped = self.events[first..].iter().any(|e| e.kind == Ev::Blocked);
                    // The boards took this one. A hook draws them out of the way of the next, and a hammer beats them there.
                    if stopped && (pull || can.hammers && !heavy && !close) {
                        // Nobody is drawn into whoever pulls.
                        let by = if thrown.is_some() { 0. } else if pull { -(d - WIDE * 2.).larger(0.).smaller(SHOVES) } else { SHOVES };
                        self.shield_driven(m, a, by);
                    }
                    let armour_back = self.sim.touch.take().map_or(0., |t| t.stopped);
                    heard = heard.larger(self.blow_heard(met, if stopped { 1. } else { armour_back }));
                    if self.player.act == Act::Attack {
                        let back = if stopped { armour_back.larger(crate::tuning::contact::GUARD_REBUFF) } else { armour_back };
                        self.tells_body(m, touch, met, stopped);
                        self.sticks(m, feels, back);
                    }
                    self.coat_lands(m, lit);
                    if lit { self.kindle(m, 0.9); }
                    self.charge_climbs(m); self.codex_struck(m);
                    if guarded || receive || heavy && can.handy { self.player.arms.counter = self.player.ready_at + BUFFER; }
                    let armour = m.armour();
                    mobs.append(&mut self.mobs); self.mobs = mobs;
                    if sweep {
                        room -= 1;
                        if room == 0 || charged && (guarded || armour > 0.) { break; }
                        if charged { left -= CLEAVE_COST; if left <= 0 { break; } }
                        // A body shields what is behind it, without cancelling the other side of a turn.
                        blocked.push((a, (WIDE / (d + WIDE)).arcsine()));
                        continue;
                    }
                    if guarded || armour > 0. || !cleaves || point { break; }
                    left -= CLEAVE_COST;
                }
            }
            if left <= 0 { break; }
        }
        if contact.is_none() {
            let far = crate::nav::ray(&self.floor, x, y, face, reach);
            if self.goods_struck(reach, false) || self.trap_struck(left, reach, arc.to_radians(), point) || self.grown_struck(reach, left, point, lit) || self.ground_hewn(left, reach) || self.hew(left, reach, point) {
                let d = down.unwrap_or(far);
                contact = Some((x + face.cosine() * d, y + face.sine() * d));
            }
        }
        self.growth_cut(reach, arc.to_radians());
        self.green_cut(reach, arc.to_radians());
        self.swept(reach, arc.to_radians(), contact.is_some());
        if contact.is_some() && !body { self.player.arms.rings(); }
        self.wear(contact.is_some());
        if let Some((cx, cy)) = contact {
            self.noise(cx, cy, if body && !thing { heard } else { crate::tuning::noise::HIT }, true);
            self.blow_dusts(cx, cy);
            self.fitting_contact(cx, cy, heavy);
            self.rune_hit(cx, cy);
            if !catch && high && can.holds && let Some(l) = self.lost.iter().skip(old).filter(|l| l.shard.is_some()).min_by(|a,b| (a.at.0 - cx).hypotenuse(a.at.1 - cy).against(&(b.at.0 - cx).hypotenuse(b.at.1 - cy))) { self.head_holds(l.id); }
        }
    }
}
