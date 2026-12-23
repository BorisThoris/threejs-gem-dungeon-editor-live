//! What a player does with fire, water and what holds the roof up.

use super::{Errand, Habits};
use crate::state::*;

#[derive(Clone, Default)]
pub struct Fires {}

pub(super) fn errands(_h: &mut Habits, _w: &World, _out: &mut Vec<Errand>) {}
pub(super) fn arrived(_h: &mut Habits, _w: &World, _e: &Errand, _i: &mut Input) {}
pub(super) fn reflex(_h: &mut Habits, _w: &World, _i: &mut Input) {}
