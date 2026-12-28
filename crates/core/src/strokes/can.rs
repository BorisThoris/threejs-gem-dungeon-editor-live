//! What can be done with the weapon in hand, whatever it is called and wherever it came from. It follows from the shape of what is left of
//! it and from how that lands (`gem_matter::arms`), so a hammer off the floor is a hammer, and a haft that has lost its head is a stick.
//! How long each blow takes and how far it goes stays with the weapon that was made for it: see `tuning::arms`.
use gem_matter::same::{Alike, Same};
use gem_matter::arms::{Force, Shape, force};
use gem_matter::bank::fibrous;
use gem_matter::{Act, Part, Plan, R, Stuff, V, Zone, hands, plan, pose};
use crate::blows::arm;
use crate::state::Player;
use crate::tuning::arms::{CRUSHES_FROM, HANDY_ARM, HANGS_OFF, LONG_ARM};
use crate::tuning::takes::WRIST;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArmCan {
    /// Its heavy blow comes down from overhead.
    pub raised: bool,
    /// That blow goes on through whoever it cuts, into the next.
    pub cleaves: bool,
    /// It has a head on a haft that crushes.
    pub hammers: bool,
    /// What lands is weight more than an edge or a point.
    pub blunt: bool,
    /// Something at the end of it catches: a beak, a beard or a chain. It pulls where others push.
    pub hooks: bool,
    /// The head stays in stone that it was driven into, and can be levered.
    pub holds: bool,
    /// It draws whoever it catches nearer, and their shield aside.
    pub drags: bool,
    /// It strikes far from the hand, and only its haft is there for whoever is close.
    pub far: bool,
    /// Whoever runs on to it, held still, does the work.
    pub braces: bool,
    /// It is so short, or so light at the end, that the hand is back at once.
    pub handy: bool,
    /// It gets at a chain or a rope that hangs in the way.
    pub lines: bool,
}
impl ArmCan {
    fn of(p: &Plan, parts: &[Part], held: impl Fn(usize) -> Option<Stuff>, grip: (V, R)) -> ArmCan {
        let Some(s) = Shape::of(p, parts, &held, grip, WRIST) else { return ArmCan::default() };
        let k = force(p, &held, false).unwrap_or(Force::BLUNT);
        let k = if k.edge > 0. && collar(p, parts, &held, grip.1) { k.dulled(0.) } else { k };
        let blunt = k.blunt > k.edge + k.point;
        let long = s.long > LONG_ARM;
        let hangs = s.haft && hangs(p, parts, &held);
        let pole = s.haft && long;
        // A long blade is raised for its length. On a haft it is the head that is worth raising, if one can still get it up there.
        let raised = if s.haft { !long && !hangs && (!blunt || k.weight > CRUSHES_FROM) } else { long };
        let hammers = raised && s.haft && blunt;
        let cleaves = raised && k.edge > k.point + k.blunt;
        // The corner of a hammer stands out as well, and nothing hangs on that.
        let hooks = s.hook && !hammers || hangs;
        let far = pole || hangs;
        let handy = if s.haft { !far && !hammers && !cleaves } else { s.long < HANDY_ARM };
        ArmCan {
            raised, cleaves, hammers, blunt, hooks, far, handy,
            holds: hooks || hammers,
            drags: pole && s.hook || hangs,
            braces: pole && !s.hook,
            lines: far || handy && !s.haft,
        }
    }
}
/// Whether the heaviest part of it is thinnest along the weapon, as a ring round a haft is. However flat that is, it has no edge to cut with.
fn collar(p: &Plan, parts: &[Part], held: impl Fn(usize) -> Option<Stuff>, grip: R) -> bool {
    let mut weighs = vec![0f32; p.parts];
    for (i, s) in p.slots.iter().enumerate() { if let Some(of) = held(i) { weighs[s.part as usize] += of.weighs(); } }
    let Some((head, _)) = weighs.iter().enumerate().max_by(|a, b| a.1.against(b.1).then(b.0.cmp(&a.0))) else { return false };
    let (mut a, mut b) = ([f32::MAX; 3], [f32::MIN; 3]);
    for (_, s) in p.slots.iter().enumerate().filter(|(i, s)| s.part as usize == head && held(*i).is_some()) {
        let at = grip.back(parts[head].put(s.at));
        for (k, v) in [at.0, at.1, at.2].into_iter().enumerate() { a[k] = a[k].smaller(v); b[k] = b[k].larger(v); }
    }
    let [across, thick, along] = std::array::from_fn(|k| b[k] - a[k]);
    along < across.smaller(thick)
}
/// Whether the heaviest part of it is not on the haft at all, but swings beside it at the end of something.
fn hangs(p: &Plan, parts: &[Part], held: impl Fn(usize) -> Option<Stuff>) -> bool {
    let mut weighs = vec![0f32; p.parts];
    let mut wood = vec![];
    let spot = |i: usize| parts[p.slots[i].part as usize].put(p.slots[i].at);
    for (i, s) in p.slots.iter().enumerate() {
        let Some(of) = held(i) else { continue };
        weighs[s.part as usize] += of.heft();
        if fibrous(of) { wood.push(spot(i)); }
    }
    let furthest = |from: V| wood.iter().copied().max_by(|a, b| (*a - from).len().against(&(*b - from).len()));
    let Some(butt) = wood.first().and_then(|w| furthest(*w)) else { return false };
    let Some(end) = furthest(butt) else { return false };
    let (along, long) = ((end - butt).norm(), (end - butt).len());
    let Some((head, _)) = weighs.iter().enumerate().max_by(|a, b| a.1.against(b.1).then(b.0.cmp(&a.0))) else { return false };
    let off = |at: V| { let r = at - butt; (r - along * r.dot(along)).len() };
    let near = (0..p.slots.len()).filter(|i| p.slots[*i].part as usize == head && held(*i).is_some()).map(|i| off(spot(i))).fold(f32::MAX, Alike::smaller);
    near > long * HANGS_OFF
}

impl Player {
    /// What the weapon in hand can do as it is now, broken or whole.
    pub fn arm_can(&self) -> ArmCan {
        let w = self.weapon;
        // What shoots is only good for its butt.
        if w.info().balls > 0 || w.uses_shafts() { return ArmCan { blunt: w.info().balls > 0, ..ArmCan::default() }; }
        let mut parts = vec![];
        if let Some(k) = self.found() {
            pose(k.figure, Act::Idle, 0., &mut parts);
            return ArmCan::of(plan(k.figure), &parts, |i| k.body.skin.get(i).filter(|s| s.held).map(|s| s.stuff), k.grip);
        }
        let f = arm(w);
        let p = plan(f);
        pose(f, Act::Idle, 0., &mut parts);
        ArmCan::of(p, &parts, |i| (p.slots[i].zone == Zone::Held && self.gear.there(w, i)).then(|| p.slots[i].stuff), hands::grip(f, Act::Idle, 0.))
    }
}
