//! Where the pilot's suit docks, and what Enter does in it.
//!
//! Under survival rules a suit goes home by docking (`Sim::docked`, the own state's DOCKED flag):
//! at rest in the dock's ring of lights off the docking hub's mouth, or standing on the deck hatch
//! in that mouth. The HUD marks where and says ENTER there.
//!
//! In a suit, Enter asks to dock where the suit is docked or coming in to dock (within
//! [`APPROACH`] of it, where the HUD's marker says to come to rest), so the dock's refusals
//! ("come to rest inside ...") come where they teach something. Anywhere else, and under arcade
//! rules (where the dock buys a hold by itself), Enter opens the radio, as it does on foot
//! (the browser's `chat.rs`); on the chart it sets a course. [`EnterKey`] routes each press.

use bc_proto::snapshot::own_flags;
use bc_sim::content::salvage::{DOCK_CENTER, DOCK_RADIUS};
use glam::Vec3;

use crate::ClientCore;

/// How near the dock's middle a suit is coming in to dock, m: its ring and 100 m more, well clear of
/// the hub's mouth and the bays' doors round it, which a launch comes out of (a suit landed on the
/// deck hatch is docked: its own state says so).
pub const APPROACH: f32 = DOCK_RADIUS + 100.0;

/// Whether a suit at `pos` is coming in to dock.
pub fn near(pos: Vec3) -> bool {
    pos.distance_squared(DOCK_CENTER) <= APPROACH * APPROACH
}

/// Whether Enter asks to dock: the suit docked (the own state's flag), or at `pos` coming in.
fn docks(docked: bool, pos: Option<Vec3>) -> bool {
    docked || pos.is_some_and(near)
}

/// Where a press of Enter goes. It's decided once a frame, before anything acts on it (the
/// browser's radio decides, and its docking and the docking hints read what was decided), so one
/// press never does both, nor neither, though the suit moves on between them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnterKey {
    /// Not pressed, or nothing here takes it: a panel up, a sequence playing, the chart (which
    /// keeps it for a course).
    #[default]
    Unused,
    /// The suit asks to dock.
    Dock,
    /// The radio's line opens.
    Radio,
}

impl EnterKey {
    /// A press of Enter, with the keys the game's (`free`: in the world, no panel up, the radio's
    /// line shut): walking (`on_foot`), the radio's; in a suit (`in_suit`: off the chart and out of
    /// the bay's sequences), the dock's where the suit docks ([`enter_docks`]: `docks`), the
    /// radio's anywhere else.
    pub fn route(pressed: bool, free: bool, on_foot: bool, in_suit: bool, docks: bool) -> Self {
        if !pressed || !free {
            EnterKey::Unused
        } else if on_foot {
            EnterKey::Radio
        } else if in_suit {
            if docks { EnterKey::Dock } else { EnterKey::Radio }
        } else {
            EnterKey::Unused
        }
    }
}

/// Whether Enter, in the pilot's own suit, asks to dock (else it opens the radio): under survival
/// rules, the suit alive, and docked or coming in ([`near`]), as drawn this frame. What the
/// docking and the radio both read, and the HUD's marker says.
pub fn enter_docks(core: &ClientCore) -> bool {
    let survival = core.welcome.is_some_and(|w| w.survival);
    let Some(own) = core.world.own.filter(|o| o.alive && survival) else { return false };
    let pos = core.own_view().filter(|v| v.alive).map(|v| v.pos);
    docks(own.flags & own_flags::DOCKED != 0, pos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bc_sim::colony::hub::{BAY_DOOR_X, BAY_RADIUS};
    use bc_sim::field::FIELD_CENTER;
    use bc_sim::world::COLONY_CENTER;

    /// One press goes one place: on foot to the radio; in a suit to the dock where it docks, else
    /// to the radio; nowhere with a panel up, on the chart or in a sequence.
    #[test]
    fn one_press_of_enter_goes_one_place() {
        use EnterKey::{Dock, Radio, Unused};
        let route = EnterKey::route;
        assert_eq!(route(true, true, true, false, false), Radio, "on foot");
        assert_eq!(route(true, true, true, false, true), Radio, "on foot, though the suit is docked");
        assert_eq!(route(true, true, false, true, true), Dock, "coming in to dock");
        assert_eq!(route(true, true, false, true, false), Radio, "out in the field");
        assert_eq!(route(true, true, false, false, true), Unused, "on the chart, or in a sequence");
        assert_eq!(route(true, false, false, true, true), Unused, "a panel up, or the line open");
        assert_eq!(route(true, false, true, false, false), Unused, "a terminal's panel");
        assert_eq!(route(false, true, false, true, true), Unused, "not pressed");
        assert_eq!(EnterKey::default(), Unused);
    }

    /// Out in the sector: in the ring (at rest or not), or docked on the hub's deck hatch, Enter
    /// docks (or is told to come to rest); out by the bays' doors, where a launch throws a suit, and
    /// over the field, it doesn't.
    #[test]
    fn out_in_the_sector_enter_docks_at_the_dock_and_its_deck_hatch_only() {
        let dock = Home::Dock;
        assert!(docks(true, None), "docked, wherever it's drawn");
        assert!(docks(false, Some(DOCK_CENTER + Vec3::Y * (DOCK_RADIUS * 0.9))));
        assert!(docks(false, Some(DOCK_CENTER - Vec3::X * DOCK_RADIUS * 1.3)), "coming in");
        let door = COLONY_CENTER + Vec3::new(BAY_DOOR_X, BAY_RADIUS, 0.0);
        assert!(!docks(false, Some(door)), "out of the bay's door");
        assert!(!docks(false, Some(FIELD_CENTER)));
        assert!(!docks(false, None));
    }
}
