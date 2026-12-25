//! What one seat does, step by step: the steps that are kept, one after another without a gap.

use crate::item::Item;
use crate::tuning::KEPT;
use std::collections::VecDeque;

#[derive(Default)]
pub struct Stream { /// The step before the first that is kept.
    gone: u32, items: VecDeque<Item>, /// How far it went when whoever orders things now took over.
    pub forks: u32 }
impl Stream {
    /// The last step there is anything of.
    pub fn last(&self) -> u32 { self.gone + self.items.len() as u32 }
    /// The first that can still be told.
    pub fn first(&self) -> u32 { self.gone + 1 }
    pub fn push(&mut self, i: Item) { self.items.push_back(i); }
    pub fn at(&self, step: u32) -> Option<&Item> { self.items.get(step.checked_sub(self.gone + 1)? as usize) }
    pub fn after(&self, step: u32) -> impl Iterator<Item = &Item> { self.items.range((step.saturating_sub(self.gone) as usize).min(self.items.len())..) }
    /// Those of a run that are new, up to this step. What does not join on to what there is has come too early: it is sent again.
    pub fn join(&mut self, from: u32, items: Vec<Item>, to: u32) {
        for (k, i) in items.into_iter().enumerate() {
            if from.checked_add(k as u32) == Some(self.last() + 1) && self.last() < to && self.items.len() < 2 * KEPT { self.push(i); }
        }
    }
    /// Lets go of everything up to this step.
    pub fn forget(&mut self, to: u32) { while self.gone < to && self.items.pop_front().is_some() { self.gone += 1; } }
    /// Whatever comes after this step did not happen.
    pub fn cut(&mut self, to: u32) { if to <= self.gone { *self = Stream::from(to); } else { self.items.truncate((to - self.gone) as usize); } }
    /// Nothing yet, after this step.
    pub fn from(step: u32) -> Stream { Stream { gone: step, ..Stream::default() } }
}
