//! Directions from the road book refer to fixtures and ground in this yard.

use crate::{World, map::Thing};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Project { Timber, Reeds, Garden, Shelter, Brushwood, Lightstone, Iron, Footbridge, Creel }

impl Project {
    pub const ALL: [Self; 9] = [Self::Timber, Self::Reeds, Self::Garden, Self::Shelter, Self::Brushwood, Self::Lightstone, Self::Iron, Self::Footbridge, Self::Creel];

    pub fn name(self) -> &'static str { match self {
        Self::Timber => "Timber saw", Self::Reeds => "Reed nursery", Self::Garden => "Kitchen garden", Self::Shelter => "Meadow shelter",
        Self::Brushwood => "Brushwood", Self::Lightstone => "Cave light stone", Self::Iron => "Foothill iron",
        Self::Footbridge => "Lake footbridge",
        Self::Creel => "Fishing creel",
    } }
}

pub struct ProjectBrief { pub at: Option<(f32, f32)>, pub notice: String }

impl World {
    pub fn project_brief(&self, project: Project) -> Option<ProjectBrief> {
        if !self.village_jobs_here() { return None; }
        let at = |t: &Thing| (t.x, t.y);
        let (at, notice) = match project {
            Project::Timber => {
                let here = self.floor.things.iter().find(|t| !t.gone && crate::west::is_saw(t))
                    .or_else(|| self.floor.things.iter().find(|t| !t.gone && crate::west::is_windfall(t)));
                (here.map(at), self.timber_saw_note().unwrap_or_else(|| "No windfall is ready by the lean-to.".into()))
            }
            Project::Reeds => {
                let mut note = self.reed_nursery_order()?;
                if self.player.gear.plates.is_none() {
                    note.push_str(&format!(" Crouch at Orra to weave a starter mantle for {} leaf.", crate::coat_repair::reed_weave_cost()));
                }
                (self.reed_nursery_mark(), note)
            }
            Project::Garden => self.garden_project_brief(),
            Project::Shelter => self.meadow_shelter_brief(),
            Project::Brushwood => self.brushwood_project(),
            Project::Lightstone => self.cave_stone_brief(),
            Project::Iron => self.foothill_iron_brief(),
            Project::Footbridge => self.footbridge_brief(),
            Project::Creel => self.creel_brief(),
        };
        Some(ProjectBrief { at, notice })
    }
}
