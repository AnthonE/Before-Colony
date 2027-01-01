//! A first drone a new pilot can kill: the Almagest's scout off the dock.
//!
//! The patrols keep to the field, seventeen kilometres from the dock, every squad within reach of
//! every other's prey: a new pilot who flies out to them in a second-hand suit meets them all at
//! once. So a pilot who has never downed a drone has one of their own to meet first
//! ([`Sim::field_scout`]): a lone Corvus watching the dock, straight ahead of the bays' doors. It
//! circles its post until its pilot comes within [`WARY`] of it, and leaves everyone else alone
//! unless somebody hurts it (so new pilots out together each have one to fight, not each other's too);
//! fights closer in than a patrol's drone and shoots worse ([`SCOUT`](crate::ai::SCOUT)); and goes
//! when its pilot's suit does. Downed by somebody else, another takes its place: without one, the
//! nearest drone is a patrol's. It's no part of the patrols: they neither count it nor give it orders.

use bc_proto::{Faction, FrameId, NO_SLOT, Part, PilotKind};
use glam::Vec3;

use super::Sim;
use crate::content::frame;
use crate::content::salvage::DOCK_CENTER;
use crate::handle::SuitId;
use crate::math::{cos, look_rotation, sin, sqrt};

/// A scout's post: this far beyond the dock, the way the bays' doors face, m. Off the line of it the
/// posts of one slot after another fill a disc, so new pilots' scouts keep apart: the first this
/// far off, m, and out from there by this times the square root of how many came before.
pub const POST_OUT: f32 = 2_200.0;
const POST_OFF: f32 = 300.0;
const POST_SPREAD: f32 = 420.0;
/// The turn between one post and the next (the golden angle), radians.
const POST_TURN: f32 = 2.399_963;
/// It goes after its pilot this near its post, m; once hurt, after anyone this near ([`Sim::scout_step`]).
pub const WARY: f32 = 1_600.0;
const HURT: f32 = 4_500.0;

/// Where the scout for the pilot in slot `slot` keeps its post, sector frame, m.
pub fn post(slot: usize) -> Vec3 {
    let k = (slot % 16) as f32;
    let (turn, off) = (k * POST_TURN, POST_OFF + POST_SPREAD * sqrt(k));
    DOCK_CENTER + Vec3::new(-POST_OUT, off * cos(turn), off * sin(turn))
}

impl Sim {
    /// Puts a scout at its post for the pilot flying `id`, who has never downed a drone. `None` if
    /// the sector keeps no drones, or is full.
    pub fn field_scout(&mut self, id: SuitId) -> Option<SuitId> {
        if self.cfg.target_drones == 0 || !self.suits.valid(id) {
            return None;
        }
        let at = post(id.idx());
        let rot = look_rotation(DOCK_CENTER - at, Vec3::Y);
        let scout = self.spawn_at(FrameId::Corvus, Faction::Almagest, PilotKind::Drone, at, rot)?;
        let ai = &mut self.suits.ai[scout.idx()];
        ai.quarry = Some(id);
        ai.only = id.idx() as u16;
        ai.leash = WARY;
        ai.owed = true;
        Some(scout)
    }

    /// Whether suit `i` is a scout.
    pub fn is_scout(&self, i: usize) -> bool {
        self.suits.pilot[i] == PilotKind::Drone && self.suits.ai[i].quarry.is_some()
    }

    /// Every second: a scout that's been hurt goes after whoever is about, one whose pilot's suit is
    /// gone (docked, lost and cleared away) goes too, and one somebody else downed is replaced.
    pub(super) fn scout_step(&mut self) {
        for i in 0..self.suits.cap {
            if !self.suits.used.get(i) || !self.is_scout(i) {
                continue;
            }
            let gone = self.suits.ai[i].quarry.is_none_or(|q| !self.suits.valid(q));
            if gone && self.suits.alive.get(i) {
                self.suits.release(i);
                continue;
            }
            if !self.suits.alive.get(i) {
                let owed = core::mem::take(&mut self.suits.ai[i].owed);
                if let Some(q) = self.suits.ai[i].quarry.filter(|q| owed && self.suits.alive.get(q.idx())) {
                    let _ = self.field_scout(q);
                }
                continue;
            }
            let whole = frame(self.suits.frame[i]).part_hp;
            let hurt = (0..Part::COUNT).any(|p| self.suits.part_hp[i][p] < whole[p]);
            if hurt {
                (self.suits.ai[i].leash, self.suits.ai[i].only) = (HURT, NO_SLOT);
            }
        }
    }
}
