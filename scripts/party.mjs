#!/usr/bin/env node
// Puts one to four players into the rules: `node scripts/party.mjs [checkout]` puts the hooks for `crates/core/src/party.rs`
// where they belong, in whatever state the code is. Run again it changes nothing. `--check` writes nothing and says what is
// missing. A place that is not found, or found twice, is an error and nothing at all is written: look what became of it, and
// change the rule for it below.
//
// `self.player` stays whoever is seated, so most of the code needs no change. What does is a place that asks about somebody
// in particular: whoever is nearest, everybody, whoever did it. `--list` names the functions that speak of the player and that
// nobody has sorted yet (`party.known.txt`): decide for each whether the right one is seated when it runs.
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const SRC = 'crates/core/src';
const EACH = 'self.each(|w| {';

// put: `find` (once in that function) becomes `put`. In `put`, $& is what was found.
// before, after: a line goes before or after the one that begins with `at`.
// each: the lines from the one that begins with `from` to the one that begins with `to` are done as everybody in turn.
// front: the function goes on as `as`, and a new one stands before it.
// end: goes at the end of the file, unless the first line of it is there.
// unless: with that in the function there is nothing to do in it.
// maybe: such a function is not in every state of the code. whenever: nor is such a line.
export const RULES = [
  { file: 'lib.rs', put: 'pub mod party;\n$&', find: 'pub mod passage;', or: ['mod passage;'] },
  { file: 'tuning.rs', end: `/// Several players in one world.
pub mod party {
    /// How near the stair everybody who stands has to be before the party goes down.
    pub const WAITS: f32 = 4.;
    /// Steps between two looks round for somebody else to be after.
    pub const LOOKS: u32 = 6;
    /// Somebody it does not notice counts as so many times as far away; the one it is after already as so much nearer.
    pub const UNSEEN: f32 = 4.;
    pub const KEEPS_TO: f32 = 0.7;
    /// Whoever strikes it has its mind for so many seconds.
    pub const GRUDGE: f32 = 3.;
    /// Friends who stand nearer than this drift apart, each so many tiles a second. It is far less than anybody walks, so whoever
    /// wants past somebody in a doorway gets past: nobody can shut a friend in.
    pub const APART: f32 = 0.8;
    pub const DRIFTS: f32 = 0.8;
}
` },
  { file: 'places.rs', find: 'shown, asleep,\n    }', put: 'shown, asleep, party,\n    }' },
  { file: 'state.rs', after: '    pub party: crate::party::Party,', at: 'pub struct World {' },
  // The exact save is of one player as yet.
  { file: 'state.rs', find: 'anew { events: vec![], asleep: Default::default()', put: '$&, party: Default::default()' },
  { file: 'green.rs', find: 'next: usize, under: usize', put: 'next: usize, pub(crate) under: usize' },
  { file: 'ether.rs', find: '\n    host: u32,', put: '\n    pub(crate) host: u32,' },
  { file: 'sim.rs', fn: 'arriving', find: 'let mut w = World {', put: '$& party: Default::default(),' },
  { file: 'tape.rs', fn: 'sums', as: 'sums_one', find: 'let World {', put: '$& party: _,' },
  { file: 'tape.rs', before: 'pub mod party;', at: '/// Steps between two marks' },
  { file: 'tape.rs', front: 'sums', as: 'sums_one', text: [
    "/// What stands in the world, as numbers. Of a party, of everybody in it: see `party::sums`.",
    "pub fn sums(w: &World) -> Vec<(&'static str, u64)> { crate::party::sums(w, sums_one) }"], bare: true },

  // The step.
  { file: 'sim.rs', front: 'step', as: 'steps', text: [
    '    pub fn step(&mut self, input: &Input) { self.step_party(std::slice::from_ref(input)); }',
    '    /// One step, with an input for each seat. Whoever gets none does nothing.',
    '    pub fn step_party(&mut self, inputs: &[Input]) {',
    '        let given = self.party_given(inputs);',
    '        if !self.sim.links.others() { self.steps(&given); } else if self.party.alone() { self.steps_all(&given); } else { self.steps_apart(&given); }',
    '        self.sit(0);',
    '    }'],
    head: ['pub fn step(&mut self, input: &Input) {', 'pub(crate) fn steps(&mut self, given: &crate::party::Given) {\n        self.sim.cries.clear();\n        let input = &given.any;'] },
  { file: 'sim.rs', fn: 'steps', from: 'self.move_player(input);', to: 'if self.phase != Phase::Play { return; }', keep: true,
    open: 'for k in 0..self.seats() {\n            let input = &given.all[k];\n            if !self.party_turn(k, input) { continue; }', close: '}\n        self.party_turned();' },
  { file: 'sim.rs', fn: 'steps', from: 'let at = self.player_place();', to: '}', open: EACH },
  { file: 'sim.rs', fn: 'steps', find: 'self.light_up();', put: 'self.party_lights();' },
  { file: 'sim.rs', fn: 'steps', from: 'if self.phase == Phase::Play { let now = self.target()', head: 'if w.lies_down() { return; }' },
  { file: 'sim.rs', fn: 'steps', from: 'self.fate_step();' },

  // Another floor.
  { file: 'sim.rs', front: 'opens', as: 'opens_one', text: [
    '    fn opens(&mut self, floor: Floor, known: Option<Known>) { self.party_home(); self.by(0, |w| w.opens_one(floor, known)); }'],
    head: ['fn opens(&mut self, floor: Floor, known: Option<Known>) {', 'fn opens_one(&mut self, floor: Floor, known: Option<Known>) {'] },
  { file: 'sim.rs', fn: 'opens_one', before: '        self.party_opens();', at: 'self.sets_down(self.floor.start.0, self.floor.start.1);' },
  { file: 'sim.rs', fn: 'opens_one', from: 'self.sets_down(self.floor.start.0, self.floor.start.1);', to: '(p.keys, p.kits, p.ill, p.mends)' },
  { file: 'sim.rs', fn: 'opens_one', find: 'self.ground_lands();', or: ['self.rebuild();'], put: '$&\n        self.party_lands();' },
  { file: 'sim.rs', fn: 'opens_one', find: 'self.light_up();', put: 'self.party_lights();' },
  { file: 'sim.rs', fn: 'descend', find: 'let (x, y) = (self.player.x, self.player.y);', put: 'if self.party_waits_below() || !self.party_leaves() { return; }\n        $&' },
  { file: 'ways.rs', fn: 'go_under', find: 'self.note_open();', put: 'if !self.party_leaves() { return; }\n        $&' },
  { file: 'ways.rs', fn: 'go_under', find: 'self.player = self.carried();', put: 'let mut gems = 0;\n        self.each(|w| { w.player = w.carried(); gems += w.player.gems; });\n        self.player.gems = gems;' },
  { file: 'ways.rs', fn: 'go_up', find: 'self.home_hears(', put: 'if !self.party_leaves() { return; }\n        $&' },

  // What the floor does.
  { file: 'sim.rs', fn: 'doors', find: 'let (px, py, time) = (self.player.x, self.player.y, self.time);', put: 'let time = self.time;' },
  { file: 'sim.rs', fn: 'doors', find: 'if (cx - px).hypot(cy - py) < 14. { self.floor.doors[i].seen |= self.player.room == self.floor.doors[i].room as i32; }',
    put: 'let room = d.room as i32;\n            let seen = self.anybody(|p| (cx - p.x).hypot(cy - p.y) < 14. && p.room == room);\n            self.floor.doors[i].seen |= seen;\n            self.turns_to(cx, cy);\n            let (px, py) = (self.player.x, self.player.y);' },
  { file: 'sim.rs', fn: 'things', find: 'for i in 0..self.floor.things.len() {', put: '$&\n            self.turns_to_thing(i);' },
  { file: 'sim.rs', fn: 'things', from: 'if plate != self.sim.plate_under', head: 'let plate = w.plate_here(plate);' },
  { file: 'sim.rs', fn: 'steps', find: 'self.things();', or: ['self.things(nearby);'], put: '$&\n        self.sits_back();' },
  { file: 'sim.rs', fn: 'memory', find: 'let room = self.player.room;', put: 'let room = self.memory.as_ref().map(|m| m.room).filter(|r| self.anybody(|p| p.room == *r)).unwrap_or(self.player.room);' },
  { file: 'sim.rs', fn: 'explosion', find: 'if hits(self, self.player.x, self.player.y) {', put: 'self.each(|w| { if hits(w, w.player.x, w.player.y) {' },
  { file: 'sim.rs', fn: 'arena', from: 'let (dx, dy) = (self.player.x - a.x', to: 'if hit {', head: 'let Some(a) = w.arena.clone().filter(|a| w.arms_reach(a.room)) else { return };' },
  { file: 'sim.rs', fn: 'far_room', find: '        let (px, py) = (self.player.x, self.player.y);\n', put: '' },
  { file: 'sim.rs', fn: 'far_room', find: '(((r.x + r.w / 2) as f32 - px).abs() + ((r.y + r.h / 2) as f32 - py).abs()) as i32', put: 'self.party_far((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32) as i32' },
  { file: 'traps.rs', fn: 'trap_bites', unless: 'self.each(', find: 'let (px, py) = (self.player.x, self.player.y);\n        let mut bit = false;', put: 'let mut bit = false;\n        let (px, py) = (self.player.x, self.player.y);' },
  { file: 'traps.rs', fn: 'trap_bites', from: 'let (px, py) = (self.player.x', to: '}' },
  { file: 'traps.rs', fn: 'trap_bites', find: 'bit = w.time >= w.player.safe_until;', put: 'bit |= w.time >= w.player.safe_until;' },
  { file: 'darts.rs', fn: 'dart_flies', find: 'let (on, off) = q.near(self.player.x, self.player.y);', put: 'let first = self.party_least(|p| { let (on, off) = q.near(p.x, p.y); (off.abs() < 0.5 && on > behind && on < to).then_some(on) });\n        self.sit(first);\n        $&' },
  { file: 'support.rs', fn: 'crushes', from: 'if (self.player.x - x).hypot' },
  { file: 'made.rs', fn: 'sac_bursts', from: 'if (self.player.x - x).hypot' },
  { file: 'shards.rs', fn: 'shard_strikes', unless: 'let under = if s.yours { 0 } else { self.those(|p| player_contact(p).is_some()) };',
    find: 'if !s.yours && on(self.player.x, self.player.y, self.player.z, 0.2, 1.6).is_some_and(|v| s.mass * v > HURTS_YOU) {',
    put: 'let under = if s.yours { 0 } else { self.those(|p| on(p.x, p.y, p.z, 0.2, 1.6).is_some_and(|v| s.mass * v > HURTS_YOU)) };\n        if under != 0 {' },
  { file: 'shards.rs', fn: 'shard_strikes', unless: 'self.each_of(under, |w| {\n                if let Some((_, of)) = player_contact(&w.player) {\n                    w.felled_on(',
    from: 'self.felled_on(match s.of.breaks()', open: 'self.each_of(under, |w| {' },
  { file: 'shards.rs', fn: 'leans_on', find: 'hypot(y - at.1) < s.reach + 0.4;', put: 'hypot(y - at.1) < reach;' },
  { file: 'shards.rs', fn: 'leans_on', find: 'let near = |x: f32, y: f32|', put: 'let reach = s.reach + 0.4;\n            $&' },
  { file: 'shards.rs', fn: 'leans_on', from: 'let (px, py, pz, tall) = (self.player.x', to: '}', nth: 2 },
  { file: 'growth.rs', fn: 'caps_step', find: 'near(self.player.x, self.player.y) && self.player.moving', put: 'self.anybody(|p| near(p.x, p.y) && p.moving)' },
  { file: 'smoke.rs', find: 'pub(crate) fn gas_cap(&mut self, x: f32, y: f32) -> bool {', put: 'pub(crate) fn gas_cap(&mut self, x: f32, y: f32) -> u8 {' },
  { file: 'smoke.rs', fn: 'gas_cap', find: '\n        in_it(self, self.player.x, self.player.y)', put: '\n        self.those(|p| in_it(self, p.x, p.y))' },
  { file: 'growth.rs', fn: 'cap_bursts', find: 'if self.gas_cap(x, y) && self.phase == Phase::Play { self.player.mire_until = self.player.mire_until.max(self.time + CHOKES); self.say("Spores. Your chest shuts, and your legs with it."); }',
    put: 'let breathe = self.gas_cap(x, y);\n        if self.phase == Phase::Play { self.each_of(breathe, |w| { w.player.mire_until = w.player.mire_until.max(w.time + CHOKES); w.say("Spores. Your chest shuts, and your legs with it."); }); }' },
  { file: 'growth.rs', fn: 'cap_bursts', find: 'self.time < self.player.blade_lit_until && reached(self, self.player.x, self.player.y)', put: 'self.anybody(|p| self.time < p.blade_lit_until && reached(self, p.x, p.y))' },
  { file: 'poison.rs', fn: 'poison_splash', from: 'if near(self.player.x' },
  { file: 'poison.rs', fn: 'poison_step', from: 'self.poison_player();' },
  { file: 'wet.rs', fn: 'arc', find: 'let stands = |x: f32, y: f32| lit.contains', put: 'let draws = self.party_draws();\n        $&' },
  { file: 'wet.rs', fn: 'arc', find: 'let jumps = || {', put: 'let jumps = |p: &crate::state::Player| {' },
  { file: 'wet.rs', fn: 'arc', find: 'stands(self.player.x + a, self.player.y + b)', put: 'stands(p.x + a, p.y + b)' },
  { file: 'wet.rs', fn: 'arc', find: 'let me = !self.sim.wild && (stands(self.player.x, self.player.y) || self.draws_charge() && jumps());', put: 'let me = if self.sim.wild { 0 } else { self.everybody().filter(|(k, p)| stands(p.x, p.y) || draws >> k & 1 == 1 && jumps(p)).fold(0u8, |a, (k, _)| a | 1 << k) };' },
  { file: 'wet.rs', fn: 'arc', find: 'if me { self.sear(', put: 'self.each_of(me, |w| w.sear(' },
  { file: 'wet.rs', fn: 'arc', find: 'through the wet", ax, ay); }', put: 'through the wet", ax, ay));' },
  { file: 'sky.rs', fn: 'rain_quenches', from: 'if self.time < self.player.blade_lit_until' },
  { file: 'secrets/tales.rs', fn: 'tales_step', find: '(m.x - self.player.x).hypot(m.y - self.player.y) > STAYS', put: 'about.iter().all(|p| (m.x - p.0).hypot(m.y - p.1) > STAYS)' },
  { file: 'secrets/tales.rs', fn: 'tales_step', find: 'let s = &self.secrets.scenes[k];', put: 'let about = self.party_spots();\n            $&' },
  { file: 'tread.rs', fn: 'tread_mine', find: 'let delver = self.delver;\n        self.press(0, ', put: 'let who = self.party.feet();\n        let delver = self.delver;\n        self.press(who, ' },
  { file: 'tread.rs', fn: 'tread_step', find: 'self.soaks_sole(0, self.player.x, self.player.y);', put: 'self.each(|w| { let who = w.party.feet(); w.soaks_sole(who, w.player.x, w.player.y); });' },
  { file: 'tread.rs', fn: 'tread_step', find: 'w.who == 0 ||', put: 'crate::party::walks(w.who) ||' },
  { file: 'green.rs', fn: 'green_step', from: 'let i = self.floor.idx(self.player.x', to: 'if i != self.green.under' },
  { file: 'wonders.rs', fn: 'wonder_step', find: 'let Some(m) = &mut self.wonder', put: 'if let Some(r) = self.wonder.as_ref().map(|m| m.room as i32) { let k = self.party_where(|p| p.room == r); self.sit(k); }\n        $&' },
  { file: 'odd.rs', fn: 'odd_step', find: 'let room = self.player.room;', put: 'let k = self.odds.here.as_ref().map_or(0, |h| self.party_where(|p| h.rooms.iter().any(|r| *r as i32 == p.room)));\n        self.sit(k);\n        $&' },
  { file: 'fate.rs', front: 'fate_met', as: 'fate_meets', text: [
    '    /// The same for whoever let it loose.',
    '    pub(crate) fn fate_met(&mut self, row: usize, x: f32, y: f32) { let k = self.party_first(|w| w.fate_mine(x, y)); self.by(k, |w| w.fate_meets(row, x, y)); }'],
    head: ['pub(crate) fn fate_met(', 'fn fate_meets('] },

  // Creatures.
  { file: 'mobs.rs', fn: 'mobs_step', find: 'self.scent_step();', put: 'self.each(|w| w.scent_step());' },
  { file: 'mobs.rs', fn: 'mobs_step', find: '(m.px, m.py) = (m.x, m.y);', put: 'self.turns_to_quarry(m);\n            $&' },
  { file: 'mobs.rs', fn: 'mobs_step', find: 'self.appetite_ends(&mut mobs);', put: 'self.sits_back();\n        $&' },
  { file: 'mobs.rs', fn: 'wound', as: 'wound_with', find: 'let met = self.met(', put: 'self.party_struck(m);\n        $&' },
  { file: 'crown.rs', fn: 'boss', find: 'let beat = self.sim.beat;', put: 'self.turns_to_quarry(m);\n            $&' },
  { file: 'crown.rs', fn: 'boss', from: 'let (dx, dy) = (self.player.x - m.x', to: '}', nth: 1 },
  { file: 'sim.rs', fn: 'steps', find: 'self.boss();', put: '$&\n        self.sits_back();' },
  { file: 'crown.rs', fn: 'crown_acts', from: 'if ((self.player.x - m.x).hypot(self.player.y - m.y) > b.radius)' },
  { file: 'crown.rs', fn: 'crown_runs', from: 'let (dx, dy) = (self.player.x - m.x', to: 'if !b.crown.met' },
  { file: 'crown.rs', fn: 'crown_falls', as: 'crown_reward', from: 'self.player.safe_until =' },

  // Purses and grains.
  { file: 'ether.rs', fn: 'mend', find: 'self.player.lives += 1;', put: '$&\n            self.party_rises();' },
  { file: 'ether.rs', fn: 'reel_in', find: 'g.sets_out(k);', put: '$&\n            g.host |= self.party.hosts();' },
  // The one loop over every grain: built twice, so that for one player it is the loop it was.
  { file: 'ether.rs', front: 'minds', as: 'minds_of', text: ['    fn minds(&mut self) { if self.party.alone() { self.minds_of::<false>() } else { self.minds_of::<true>() } }'],
    head: ['fn minds(&mut self) {', 'fn minds_of<const PARTY: bool>(&mut self) {'] },
  { file: 'ether.rs', fn: 'minds_of', find: 'g.sets_out(k);', put: '$&\n                g.host |= self.party.hosts();' },
  { file: 'ether.rs', fn: 'minds_of', find: 'if g.host == 1 {', put: 'if g.host & 1 == 1 {' },
  { file: 'ether.rs', fn: 'minds_of', find: 'let mut pieces = std::mem::take(&mut self.sim.pieces);', put: 'self.party_counts();\n        let eyes = self.party_eyes();\n        $&' },
  { file: 'ether.rs', fn: 'minds_of', find: 'let (dx, dy) = (g.x - px, g.y - py);', put: 'let (px, py, look, beam) = if PARTY { self.party_eye(&eyes, &g, (px, py, look, beam)) } else { (px, py, look, beam) };\n            $&' },
  { file: 'ether.rs', fn: 'minds_of', find: 'got += g.worth;\n                        from = (from.0 + g.x', put: 'got += if PARTY { self.party_takes(&g) } else { g.worth };\n                        from = (from.0 + g.x' },
  { file: 'ether.rs', fn: 'minds_of', find: 'if got > 0. {', put: 'self.party_got();\n        $&' },
  { file: 'ether.rs', fn: 'join', find: 'let (px, py) = (self.player.x, self.player.y);', put: 'self.turns_to(x, y);\n        $&' },
  { file: 'ether.rs', fn: 'flames', from: 'if self.burns(self.player.x' },
  { file: 'ether.rs', fn: 'pull', find: 'let m = &self.mobs[k];', put: 'let whom = self.party_after(MobKind::Warden);\n        self.sit(whom);\n        $&' },
  { file: 'ether.rs', fn: 'ether_step', find: 'self.join();', put: '$&\n        self.sits_back();' },
  { file: 'ether.rs', fn: 'ether_step', find: 'self.odd_step();', put: '$&\n        self.sits_back();' },
  { file: 'ether.rs', fn: 'ether_step', find: 'self.pull();', put: '$&\n        self.sits_back();' },
  { file: 'ether.rs', fn: 'ether_step', from: 'self.mend();', to: 'if p.lamp_up && p.oil < 1.' },

  // Lives.
  { file: 'sim.rs', fn: 'hurt', unless: 'self.struck(by, fx, fy', find: 'if self.time < self.player.safe_until ||', put: '$& self.lies_down() ||' },
  { file: 'sim.rs', whenever: 'self.speaks(', find: 'self.speaks(input.word, input.pitch, 0);', put: 'self.speaks(input.word, input.pitch, self.party.seated as u32);' },
  { file: 'sim.rs', fn: 'struck', maybe: true, find: 'if self.time < self.player.safe_until ||', put: '$& self.lies_down() ||' },
  { file: 'wounds.rs', fn: 'struck', maybe: true, find: 'if self.time < self.player.safe_until ||', put: '$& self.lies_down() ||' },
  { file: 'sim.rs', fn: 'sear', find: 'if self.time < self.player.safe_until ||', put: '$& self.lies_down() ||' },
  { file: 'sim.rs', fn: 'lose', find: 'self.emit(Ev::Die, x, y, 0.);', put: '$&\n            if self.party_falls() { return; }' },

  // The save.
  { file: 'save.rs', front: 'write_checkpoint', as: 'write_one', text: [
    '    pub(crate) fn write_checkpoint(&mut self) { self.party_writes(World::write_one); }'],
    head: ['pub(crate) fn write_checkpoint(&mut self) {', 'fn write_one(&mut self) {'] },
  { file: 'save.rs', front: 'resume_as', as: 'resume_one', text: [
    '    pub fn resume_as(text: &str, home: crate::home::Home, shown: crate::house::Shown) -> Option<World> { crate::party::resumes(text, home, shown, World::resume_one) }'],
    head: ['pub fn resume_as(', 'fn resume_one('] },
  { file: 'save.rs', whenever: 'World::resume_with(text, None)', find: 'pub fn resume(text: &str) -> Option<World> { World::resume_with(text, None) }', put: 'pub fn resume(text: &str) -> Option<World> { crate::party::resumes(text, Default::default(), Default::default(), |text, _, _| World::resume_with(text, None)) }' },
  // `minds` is built twice, for one and for several, and what had one caller would no longer be folded into it: a call for every grain.
  { file: 'ether.rs', whenever: 'fn crawl(', find: '#[inline]\n    fn crawl(', put: '#[inline(always)]\n    fn crawl(' },
  { file: 'ether.rs', whenever: 'w.wounds_step();', find: 'w.wounds_step();', put: 'if !w.lies_down() { $& }' },
  // Heights, holes, scales, drops.
  { file: 'falls.rs', fn: 'mob_falls', maybe: true, from: 'if (self.player.x - m.x)' },
  { file: 'ground.rs', fn: 'ground_takes', maybe: true, find: 'if !here(&self.floor, self.player.x, self.player.y) { return false; }', put: 'let who = self.party_where(|p| here(&self.floor, p.x, p.y));\n        self.sit(who);\n        $&' },
  { file: 'ground.rs', fn: 'ground_dug', from: 'if (self.player.x - x).hypot(self.player.y - y) < 1.2' },
  { file: 'cages.rs', fn: 'weight_on', maybe: true, unless: 'let me = self.everybody().filter(|(_, p)| on(p.x, p.y)).fold(0., |n, (_, p)| traveller(n, p));',
    find: 'let p = &self.player;\n        let me = if on(p.x, p.y) { self.own_weight() + p.gear.plates.as_ref().map_or(0., |(f, b)| weighs(*f, b)) } else { 0. };', put: 'let me = self.everybody().filter(|(_, p)| on(p.x, p.y)).fold(0., |n, (_, p)| n + YOU + p.limbs.weighs() + p.gear.plates.as_ref().map_or(0., |(f, b)| weighs(*f, b)));' },
  { file: 'cages.rs', fn: 'cage_under', maybe: true, find: 'in_it(self.player.x, self.player.y, crate::tuning::PLAYER_R)', put: 'self.anybody(|p| in_it(p.x, p.y, crate::tuning::PLAYER_R))' },
  // Of several who are on it, whoever weighs most and is not in the air.
  { file: 'cages.rs', fn: 'cage_weigh', maybe: true, find: 'let under = self.floor.idx(self.player.x, self.player.y) == self.floor.idx(x, y);', put: 'if !self.party.alone() { let who = self.party_least(|p| (self.floor.idx(p.x, p.y) == self.floor.idx(x, y)).then(|| if p.vz == 0. { -p.limbs.weighs() } else { f32::MAX })); self.sit(who); }\n        let t = &self.floor.things[i];\n        $&' },
  { file: 'drips.rs', fn: 'drips_step', maybe: true, find: '(s.x - self.player.x).hypot(s.y - self.player.y) > NEAR', put: '!self.anybody(|p| (s.x - p.x).hypot(s.y - p.y) <= NEAR)' },
  { file: 'drips.rs', fn: 'drop_meets', maybe: true, find: 'let p = &self.player;', put: 'let p = self.seat(self.party_where(|p| (g.x - p.x).hypot(g.y - p.y) < WIDE));' },
  { file: 'changes/mimic.rs', fn: 'mimic_watched', maybe: true, find: 'self.player.x, self.player.y, false) }', put: 'self.player.x, self.player.y, false) || !self.party.alone() && self.anybody(|p| angle_gap((m.y - p.y).atan2(m.x - p.x), p.face) < WATCHED && clear(&self.floor, m.x, m.y, p.x, p.y, false)) }' },
  // What is carried, and what is thrown open.
  { file: 'carry.rs', fn: 'carry_step', maybe: true, find: 'self.fuse_in_hand();', put: 'self.each(|w| w.fuse_in_hand());' },
  { file: 'vessels.rs', fn: 'drench', maybe: true, find: 'let me = hard && near(self, self.player.x, self.player.y);', put: 'let me = if hard { self.those(|p| near(self, p.x, p.y)) } else { 0 };' },
  { file: 'vessels.rs', fn: 'drench', maybe: true, find: 'hit.len() + me as usize', put: 'hit.len() + me.count_ones() as usize' },
  { file: 'vessels.rs', fn: 'drench', maybe: true, find: 'if me { self.pour(s, self.player.x, self.player.y, each); }', put: 'self.each_of(me, |w| { w.pour(s, w.player.x, w.player.y, each); });' },
  { file: 'vessels.rs', fn: 'drench', maybe: true, find: 'if me { self.soaks_you(s, lit, at); }', put: 'self.each_of(me, |w| { w.soaks_you(s, lit, at); });' },
  // Limbs, shields, hafts, what lies open at a rest.
  { file: 'ether.rs', fn: 'ether_step', find: 'self.shields_step();', put: 'self.each(|w| w.shields_step());' },
  { file: 'shields.rs', fn: 'shields_step', find: 'if self.mobs.iter().all(|m| m.shield.is_none()) { return; }', put: 'if !self.party_leads() { return; }\n        $&' },
  // Whoever stands in what is live has it, and not only the first.
  { file: 'ether.rs', fn: 'ether_step', find: 'self.hafts_step();', put: 'let (live, mut left) = (self.sim.live.0, f32::MAX);\n        self.each(|w| { w.sim.live.0 = live; w.hafts_step(); left = left.min(w.sim.live.0); });\n        self.sim.live.0 = left;' },
  { file: 'sim.rs', fn: 'felled_on', find: 'if self.time < self.player.safe_until ||', put: '$& self.lies_down() ||' },
  { file: 'mobs.rs', fn: 'mobs_step', find: 'self.keeps_apart(m);', put: 'self.each(|w| if !w.lies_down() { w.keeps_apart(m); });' },
  { file: 'groan.rs', find: 'let (dx, dy) = (self.player.x - s.x', put: 'self.turns_to(s.x, s.y);\n        $&' },
  { file: 'litter.rs', fn: 'sheds', find: 'seen && (x - self.player.x).hypot(y - self.player.y) < SEEN', put: 'seen && self.anybody(|p| (x - p.x).hypot(y - p.y) < SEEN)' },
  { file: 'spans.rs', fn: 'boards_of', find: 'let me = if self.player_place() == k && self.player.vz == 0. { self.player.heft(self.delver) } else { 0. };', put: 'let me = self.everybody().filter(|(_, p)| f.place(p.x, p.y, p.z) == k && p.vz == 0.).fold(0., |n, (o, p)| n + p.heft(self.who(o)));' },
  // The air: each has lungs, a lantern and a blade of their own.
  { file: 'smoke.rs', find: 'struck: Vec<u32>, me: Lungs, warned: f32, bubbles: u32,', put: 'struck: Vec<u32>, pub(crate) me: Lungs, pub(crate) warned: f32, bubbles: u32,' },
  { file: 'smoke.rs', find: '\n    tells: f32, told: bool,', put: '\n    pub(crate) tells: f32, pub(crate) told: bool,' },
  { file: 'smoke.rs', fn: 'gas_breathed', from: 'if beat.is_multiple_of(BREATH) && self.phase == Phase::Play {', head: 'if w.lies_down() { return; }' },
  { file: 'smoke.rs', fn: 'gas_burns', from: 'if in_it(self.player.x, self.player.y)' },
  { file: 'smoke.rs', fn: 'gas_comes', find: 'self.lamp_soots() <= 0. && self.gathered', put: '!soots && self.gathered' },
  { file: 'smoke.rs', fn: 'gas_comes', find: 'if self.fires.is_empty()', put: 'let mut soots = false;\n        self.each(|w| soots |= w.lamp_soots() > 0.);\n        $&' },
  { file: 'smoke.rs', fn: 'gas_comes', from: 'if self.lamp_soots() > 0. {' },
  { file: 'smoke.rs', fn: 'gas_meets_flames', from: 'let (x, y) = (self.player.x, self.player.y);', to: '}' },
  { file: 'smoke.rs', fn: 'gas_meets_flames', find: 'if w.smoke.turn == 0 {', put: 'if w.smoke.turn == 0 && w.party_leads() {' },
  { file: 'smoke.rs', fn: 'gas_tells', find: 'self.smoke.bubbles += 1;', put: 'self.smoke.bubbles += self.party_leads() as u32;' },
  { file: 'smoke.rs', fn: 'smoke_step', find: 'self.gas_tells();', put: 'self.each(|w| w.gas_tells());' },
  { file: 'smoke.rs', fn: 'smoke_step', find: 'if !self.smoke.burns { self.smoke.tells = 0.; }', put: 'if !self.smoke.burns { self.each(|w| w.smoke.tells = 0.); }' },
  // What grows, and what is seen or heard of the rest.
  { file: 'changes/briar.rs', fn: 'briar_feels', find: 'let it = &self.mobs[k];', put: 'let first = self.party_least(|p| (p.moving && self.mobs[k].feels(p.x, p.y) && self.growth.at(p.x, p.y).is_some()).then(|| (p.x - foot.0).hypot(p.y - foot.1)));\n            self.sit(first);\n            $&' },
  { file: 'changes/briar.rs', fn: 'root_strikes', from: 'if (self.player.x - x).hypot(self.player.y - y) < ROOT_REACH' },
  { file: 'ether.rs', fn: 'ether_step', find: 'self.being_step();', put: '$&\n        self.sits_back();' },
  { file: 'ether.rs', fn: 'ether_step', find: 'self.secrets_step();', put: '$&\n        self.sits_back();' },
  { file: 'ether.rs', fn: 'ether_step', find: 'self.flies_step();', put: '$&\n        self.sits_back();' },
  { file: 'crumbs.rs', fn: 'crumbs_kicked', find: '(m.x - self.player.x).hypot(m.y - self.player.y) > KICK_SEEN', put: '!self.anybody(|p| (m.x - p.x).hypot(m.y - p.y) <= KICK_SEEN)' },
  { file: 'flakes.rs', fn: 'flakes_step', find: 'if (e.x - self.player.x).hypot(e.y - self.player.y) > SEEN { continue; }', put: 'if !self.anybody(|p| (e.x - p.x).hypot(e.y - p.y) <= SEEN) { continue; }\n            let who = self.whose(k);\n            self.sit(who);' },
  { file: 'flakes.rs', fn: 'off', find: '(at.0 - self.player.x).hypot(at.1 - self.player.y) > SEEN', put: '!self.anybody(|p| (at.0 - p.x).hypot(at.1 - p.y) <= SEEN)' },
  { file: 'flies.rs', fn: 'flies_step', find: 'let p = &self.player;', put: 'self.turns_to(s.x, s.y);\n        $&' },
  { file: 'gathered.rs', fn: 'gathered_step', find: '(x - self.player.x).hypot(y - self.player.y);', put: 'self.party_near(x, y);' },
  { file: 'hems.rs', fn: 'hems_step', find: 'let (px, py) = (self.player.x, self.player.y);\n        ', put: '' },
  { file: 'hems.rs', fn: 'hems_step', find: '(s.0 - px).hypot(s.1 - py) < HEARD', put: 'self.party_near(s.0, s.1) < HEARD' },
  { file: 'lying.rs', fn: 'goods_step', find: 'let p = &self.player;\n        let mut feet = vec![];\n        if p.vx.hypot(p.vy) > KICKS_AT { feet.push((p.x, p.y, p.vx, p.vy)); }', put: 'let mut feet = vec![];\n        for (_, p) in self.everybody() { if p.vx.hypot(p.vy) > KICKS_AT { feet.push((p.x, p.y, p.vx, p.vy)); } }' },
  { file: 'secrets/mouth.rs', fn: 'mouth_step', find: 'let near = (self.player.x - c.0)', put: 'self.turns_to(c.0, c.1);\n        $&' },
  { file: 'sky.rs', fn: 'draws_bolt', find: '(t.x - self.player.x).hypot(t.y - self.player.y) > SPARED', put: 'self.party_near(t.x, t.y) > SPARED' },
  { file: 'song.rs', fn: 'song_step', find: '.chain((self.player.x != self.player.px || self.player.y != self.player.py).then_some(p)).collect();', put: '.chain(self.everybody().filter(|(_, p)| p.x != p.px || p.y != p.py).map(|(_, p)| (p.x, p.y))).collect();' },
  { file: 'song.rs', fn: 'song_step', find: '(t.x - p.0).hypot(t.y - p.1) > FAR', put: 'self.party_near(t.x, t.y) > FAR' },
  { file: 'song.rs', fn: 'song_step', find: 'let p = (self.player.x, self.player.y);\n        ', put: '' },
  { file: 'torrent.rs', fn: 'torrent_pulls', from: 'let (x, y) = (self.player.x, self.player.y);', to: 'if self.wades(x, y)' },
  // Each has the room they are in for a haven, and it keeps out what it keeps out for all of them.
  { file: 'sim.rs', fn: 'steps', from: 'self.haven_step();' },
  { file: 'haven.rs', fn: 'keeps_out', find: 'self.haven.holds && self.haven.room == room', put: 'self.havens().any(|h| h.holds && h.room == room)' },
  { file: 'haven.rs', fn: 'in_haven', find: 'self.haven.holds && self.in_or_at(self.haven.room as usize, x, y)', put: 'self.havens().any(|h| h.holds && self.in_or_at(h.room as usize, x, y))' },
  { file: 'haven.rs', fn: 'haven_turns', find: 'if !self.haven.holds { return; }', put: 'if !self.havens().any(|h| h.holds) { return; }' },
  { file: 'sim.rs', find: 'self.haven.holds.then_some(self.haven.room as usize)', put: 'self.party.havens(&self.haven, self.floor.place).filter(|h| h.holds).map(|h| h.room as usize)' },
  { file: 'sim.rs', find: '!(self.haven.holds && d.room as i32 == self.haven.room)', put: '!self.party.havens(&self.haven, self.floor.place).any(|h| h.holds && d.room as i32 == h.room)' },
  // What each further player costs: `--example cost -- --players 4`.
  { file: '../examples/cost.rs', find: '            set(&mut w);\n', put: '            set(&mut w);\n            for _ in 1..players { w.joins(gem_core::Delver::ALL[0]); }\n' },
  { file: '../examples/cost.rs', find: '                w.player.lives = 9;\n', put: '                for s in 0..players { w.by(s, |w| w.player.lives = 9); }\n' },
  { file: '../examples/cost.rs', find: 'w.step(&Input { aim: Some(if name == OAK { -std::f32::consts::FRAC_PI_2 } else { k as f32 * 0.02 }), attack: k % 40 == 0, ..Default::default() });', put: 'w.step_party(&[Input { aim: Some(if name == OAK { -std::f32::consts::FRAC_PI_2 } else { k as f32 * 0.02 }), attack: k % 40 == 0, ..Default::default() }; 4][..players]);' },
  { file: '../examples/cost.rs', find: 'fn main() {\n', put: 'fn main() {\n    let players = std::env::args().skip_while(|a| a != "--players").nth(1).map_or(1, |n| n.parse::<usize>().expect("one to four").clamp(1, 4));\n' },
];

const count = (text, part) => text.split(part).length - 1;
/** Where a function stands, from its first line to its last. */
export function region(text, name) {
  const lines = text.split('\n');
  const is = new RegExp(`^( *)(pub(\\([a-z]+\\))? )?fn ${name}\\b[(<]`);
  const at = lines.flatMap((l, i) => (is.test(l) ? [i] : []));
  if (at.length !== 1) return at.length ? { twice: true } : null;
  const indent = lines[at[0]].match(/^ */)[0];
  let end = at[0];
  if (!/\}\s*$/.test(lines[end]) || count(lines[end], '{') !== count(lines[end], '}')) while (++end < lines.length && lines[end] !== `${indent}}`);
  if (end >= lines.length) return null;
  const start = lines.slice(0, at[0]).join('\n').length + (at[0] ? 1 : 0);
  return { start, end: start + lines.slice(at[0], end + 1).join('\n').length };
}

const fill = (put, found) => put.split('$&').join(found);
const as = (line) => line.replace(/\bself\b/g, 'w');
const said = (r) => `${r.file}${r.fn ? ` ${r.fn}` : ''}: ${JSON.stringify(r.find ?? r.from ?? r.at ?? r.front ?? 'the end')}`;

/** One rule on one text. Gives the text back, or throws and says why it does not fit. */
export function apply(text, r) {
  if (r.front) {
    if (region(text, r.as)) return text;
    const at = region(text, r.front);
    if (!at || at.twice) throw new Error(`${said(r)} is not there once`);
    let body = text.slice(at.start, at.end);
    if (r.bare) body = body.replace(`pub fn ${r.front}(`, `fn ${r.as}(`);
    else { if (count(body, r.head[0]) !== 1) throw new Error(`${said(r)} begins otherwise than it did`); body = body.replace(r.head[0], () => r.head[1]); }
    return `${text.slice(0, at.start)}${r.text.join('\n')}\n${body}${text.slice(at.end)}`;
  }
  if (r.end) return text.includes(r.end.split('\n')[1]) ? text : text.replace(/\n*$/, '\n') + r.end;
  let at = { start: 0, end: text.length };
  if (r.fn) {
    at = (r.as && region(text, r.as)) || region(text, r.fn);
    if (!at) { if (r.maybe) return text; throw new Error(`${said(r)}: no such function`); }
    if (at.twice) throw new Error(`${said(r)}: two functions of that name`);
  }
  const part = text.slice(at.start, at.end);
  if (r.unless && part.includes(r.unless)) return text;
  if (r.whenever && !part.includes(r.whenever)) return text;
  const back = (now) => text.slice(0, at.start) + now + text.slice(at.end);
  if (r.find !== undefined) {
    const finds = [r.find, ...(r.or ?? [])];
    // Taken out and nothing put there: it is done when it is not there.
    if (r.put === '') { if (!part.includes(r.find)) return text; } else if (finds.some((f) => part.includes(fill(r.put, f)))) return text;
    const find = finds.find((f) => count(part, f) === 1);
    if (!find) throw new Error(`${said(r)} is there ${count(part, r.find)} times`);
    return back(part.replace(find, () => fill(r.put, find)));
  }
  const lines = part.split('\n');
  if (r.at) {
    const put = r.before ?? r.after;
    if (lines.includes(put)) return text;
    const i = lines.findIndex((l) => l.trim().startsWith(r.at));
    if (i < 0) throw new Error(`${said(r)} is not there`);
    lines.splice(r.before ? i : i + 1, 0, put);
    return back(lines.join('\n'));
  }
  // Everybody in turn.
  const froms = [r.from].flat(), open = r.open ?? EACH, keep = r.keep;
  const does = (l) => (keep ? l : as(l));
  if (lines.some((l, i) => froms.some((f) => l.includes(does(f))) && lines.slice(Math.max(0, i - 4), i + 1).join('\n').includes(open.split('\n')[0]))) return text;
  const starts = lines.flatMap((l, i) => (froms.some((f) => l.trim().startsWith(f)) ? [i] : []));
  // The last line of a step may stand in it twice: the one at its end is meant.
  if (!starts.length || starts.length > 1 && !(r.from === 'self.fate_step();')) throw new Error(`${said(r)} is there ${starts.length} times`);
  const first = starts.at(-1), indent = lines[first].match(/^ */)[0];
  let last = first;
  // A block that has grown to several lines is taken whole.
  if (!r.to && lines[first].endsWith('{')) { while (++last < lines.length && lines[last] !== `${indent}}`); if (last === lines.length) throw new Error(`${said(r)} does not end`); }
  if (r.to) {
    let n = r.nth ?? 1;
    for (last = first + 1; last < lines.length; last++) if (lines[last].startsWith(indent + r.to) && !--n) break;
    if (last >= lines.length) throw new Error(`${said(r)} does not end with ${JSON.stringify(r.to)}`);
  }
  const close = r.close ?? '});', inner = lines.slice(first, last + 1).map(does);
  const now = first === last
    ? [`${indent}${open} ${r.head ? `${r.head} ` : ''}${inner[0].trim()} ${close}`]
    : [`${indent}${open}`, ...(r.head ? [`${indent}    ${r.head}`] : []), ...inner.map((l) => (l ? `    ${l}` : l)), `${indent}${close}`];
  lines.splice(first, last - first + 1, ...now);
  return back(lines.join('\n'));
}

// Where the rules reckon the same on every machine (`scripts/same.py`), their sines and angles have names of their own. The rules above
// say the short ones, and are read in the words of the checkout. Before a whole number, or asked for no other, `max` and `min` stay.
const SAME = { sin: 'sine', cos: 'cosine', sin_cos: 'sine_cosine', tan: 'tangent', asin: 'arcsine', acos: 'arccosine', atan: 'arctangent', atan2: 'arctangent2', hypot: 'hypotenuse',
  exp: 'exponential', ln: 'logarithm', powf: 'power_of', powi: 'raised', total_cmp: 'against', max: 'larger', min: 'smaller' };
const CALLED = new RegExp(`(?<=\\.)(${Object.keys(SAME).join('|')})(?=\\()(?!(?<=max|min)\\(\\s*(?:\\)|-?\\d[\\d_]*(?:[ui](?:8|16|32|64|size))?\\s*\\)))`, 'g');
/** A rule in those words. */
export const same = (r) => (typeof r === 'string' ? r.replace(CALLED, (w) => SAME[w]).replace(/^hypot\(/, 'hypotenuse(') : Array.isArray(r) ? r.map(same)
  : r && typeof r === 'object' ? Object.fromEntries(Object.entries(r).map(([k, v]) => [k, ['file', 'fn', 'as', 'front'].includes(k) ? v : same(v)])) : r);

/** All of them on a checkout. `errors` is empty if everything has its place. */
export function rewrite(root, rules = RULES) {
  const texts = new Map(), was = new Map(), errors = [];
  let done = 0;
  const alike = existsSync(join(root, 'crates/matter/src/same.rs'));
  for (const rule of rules) {
    const r = alike && !rule.file.startsWith('..') ? same(rule) : rule;
    const file = join(root, SRC, r.file);
    if (!existsSync(file)) { if (!r.maybe) errors.push(`${r.file} is not there`); continue; }
    if (!texts.has(file)) { const t = readFileSync(file, 'utf8'); texts.set(file, t); was.set(file, t); }
    try { const now = apply(texts.get(file), r); done += now !== texts.get(file); texts.set(file, now); } catch (e) { errors.push(e.message); }
  }
  return { done, errors, changed: [...texts].filter(([f, t]) => t !== was.get(f)) };
}

const files = (dir) => readdirSync(dir).flatMap((f) => { const p = join(dir, f); return statSync(p).isDirectory() ? files(p) : p.endsWith('.rs') ? [p] : []; });
/** Every function of the rules that speaks of the player, as `file function`. */
export function speaks(root) {
  const src = join(root, SRC), all = new Set();
  for (const f of files(src)) {
    const name = relative(src, f);
    if (name === 'party.rs' || name === 'bot.rs' || name.startsWith('play/')) continue;
    let fn = '';
    for (const l of readFileSync(f, 'utf8').split('\n')) {
      if (/^#\[cfg\(test\)\]/.test(l)) break;
      if (/^\s*\/\//.test(l)) continue;
      const m = l.match(/^\s*(?:pub(?:\([a-z]+\))? )?fn (\w+)/);
      if (m) fn = m[1];
      if (/\b(self|w)\.player\b/.test(l)) all.add(`${name} ${fn}`);
    }
  }
  return [...all].sort();
}

function main(args) {
  const root = args.find((a) => !a.startsWith('--')) ?? join(dirname(fileURLToPath(import.meta.url)), '..');
  if (args.includes('--list')) {
    const known = new Set(readFileSync(join(dirname(fileURLToPath(import.meta.url)), 'party.known.txt'), 'utf8').split('\n').map((l) => l.trim()));
    const fresh = speaks(root).filter((s) => !known.has(s));
    console.log(fresh.length ? `${fresh.length} functions speak of the player and are not sorted yet:\n${fresh.join('\n')}` : 'every function that speaks of the player is sorted');
    return fresh.length ? 1 : 0;
  }
  const { done, errors, changed } = rewrite(root);
  if (errors.length) { console.error(`nothing written, ${errors.length} places do not fit:\n${errors.join('\n')}`); return 1; }
  if (args.includes('--check')) { console.log(done ? `${done} hooks are missing` : 'all hooks are there'); return done ? 1 : 0; }
  for (const [f, t] of changed) writeFileSync(f, t);
  console.log(`${done} hooks put in, in ${changed.length} files; ${RULES.length} rules`);
  return 0;
}
if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
