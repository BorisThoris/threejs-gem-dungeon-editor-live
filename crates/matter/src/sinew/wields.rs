//! What a sword and a maul are to the arms that hold them, and what is asked of those at each moment of a blow, a ward and a rest.

use crate::same::Alike;
use super::guards::{self, Blow, Sight, Stance};
use super::measure::UNIT;
use super::plan::{Beats, Plan};
use super::{Ask, Stroke, Tool};
use crate::hands::{BLOW_LANDS, LIVE_SPAN};
use crate::sdf::*;
use crate::{Act, Figure};

/// The true lengths, in metres: the blade of an arming sword from the foot of its edge, and the haft of a maul from its butt to the middle of its head.
pub const BLADE: f32 = 0.80;
pub const HAFT: f32 = 1.00;
/// Where the butt of the figure's maul is below the middle of its grip, in metres.
const BUTT: f32 = 0.279;

/// A weapon that the arms know how to hold: what it weighs and how long it is, how it rests, and how it wards.
#[derive(Clone, Copy, Debug)]
pub struct Wields { pub f: Figure, pub tool: Tool, pub butt: f32, pub rest: Stance, pub ward: Stance }

impl Wields {
    /// `ruled`: the foot of the edge and its end from the middle of the grip, as the rules have them, in tiles before the eye. `long` and `heavy`:
    /// how much more than that of any other its length and its weight are. None for what these arms cannot hold yet.
    ///
    /// The weights are estimates: a sword of 1.1 kg that balances 9 cm before its cross, and a maul of 3 kg with 2.2 of them in its head. A sword keeps
    /// its hilt, which fits the hand as it is, and its blade grows from the cross. A maul grows from the grip both ways.
    pub fn of(f: Figure, ruled: [V; 2], long: f32, heavy: f32) -> Option<Wields> {
        let [foot, end] = ruled.map(|v| v * UNIT);
        let (butt, tool, rest, ward) = match f {
            Figure::ArmSword => (-0.081, Tool { mass: 1.1, middle: 0.16 * long, across: 0.060, about: 0.0008, foot, end: V(end.0, end.1, foot.2 + BLADE * long), other: None, round: 0.70, rolls: 1.6 },
                &guards::STRAIGHT_PARRY, &guards::PUT_ACROSS),
            Figure::ArmMaul => {
                let k = HAFT * long / (end.2 + BUTT);
                (-BUTT * k, Tool { mass: 3.0, middle: 0.49 * long, across: 0.20, about: 0.008, foot: foot * k, end: V(end.0, end.1, end.2 * k), other: Some((-0.31, 0.10)), round: 1.4, rolls: 0.5 },
                    &guards::ASLANT, &guards::CROSS)
            }
            _ => return None,
        };
        let turns = heavy * long * long;
        Some(Wields { f, tool: Tool { mass: tool.mass * heavy, across: tool.across * turns, about: tool.about * heavy, ..tool }, butt, rest: rest.stance(), ward: ward.stance() })
    }

    /// How the body goes with a blow.
    pub fn body(&self, act: Act) -> &'static Blow {
        match (self.f, act) { (Figure::ArmMaul, Act::Stir) => &guards::BACK_UP, (Figure::ArmMaul, Act::Charge) => &guards::SWEEP, (Figure::ArmMaul, _) => &guards::HEAVE,
            (_, Act::Open) => &guards::THRUST, _ => &guards::CUT }
    }
    /// At rest.
    pub fn stands(&self) -> Ask { Ask { stance: self.rest, held: 0., blow: None, home: None } }
    /// So far on the way to the ward, 0 to 1.
    pub fn wards(&self, up: f32) -> Ask { Ask { stance: self.rest.toward(&self.ward, up), held: up, blow: None, home: None } }
    /// Its edge is through or was stopped, and that share is behind of the time from there until the rules let its wearer act again.
    pub fn returns(&self, share: f32) -> Ask { Ask { home: Some(share), ..self.stands() } }
    /// At `u` of a stroke, before its edge is through. `live`: how much of the edge can touch somebody. `line`: the line of the rules at a moment
    /// of it, and how the edge looks.
    pub fn strikes(&self, plan: &Plan, u: f32, live: f32, line: impl Fn(f32) -> (Sight, V)) -> Ask {
        let b = beats(1., 1.);
        let at = u.larger(b.from);
        let (sight, edge) = line(at);
        Ask { blow: Some(Stroke { sight, edge, knot: plan.at(at), way: b.out(u, &self.tool), live }), ..self.stands() }
    }
}

/// How a blow goes that takes so long to land and so long after it, in seconds.
pub fn beats(wind: f32, back: f32) -> Beats { Beats { from: LIVE_SPAN.0, lands: BLOW_LANDS, through: LIVE_SPAN.1, ends: 5. / 7., wind: wind / BLOW_LANDS, back: back * 7. / 4. } }
