//! A beam as drawn at a moment: where its head is, and where it stopped, if it has.
//!
//! A shot is drawn from the moment it leaves the muzzle, never before (its head is never behind
//! the gun), and up to a suit it struck (the server's `Hit` cuts it there, [`Beam::end`]). What else
//! stops a shot (rocks, the colony's hull, the landmarks, a ward) is the view's to find, from what it
//! draws.

use bc_sim::TICK_HZ;
use glam::Vec3;

use crate::world::Beam;

/// A beam at a moment.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Where it left the gun, as drawn.
    pub origin: Vec3,
    /// Its head, or where it stopped.
    pub head: Vec3,
    pub dir: Vec3,
    /// How far it has flown from the gun, m (up to where it stopped).
    pub travelled: f32,
    /// Where it struck a suit by now, if it has (the sparks are the hit's own).
    pub stop: Option<Vec3>,
}

/// Beam `b` at `t` on the clock it's drawn on, leaving `origin` at `spawn` (its own, or, for an own
/// shot heard of late, where and when it was first drawn leaving the gun). None before it leaves the
/// gun or after its life.
pub fn sample(b: &Beam, origin: Vec3, spawn: f64, t: f64) -> Option<Sample> {
    if t < spawn || t > spawn + b.ttl_ticks {
        return None;
    }
    let dir = b.velocity.normalize_or(Vec3::Z);
    let head = origin + b.velocity * ((t - spawn) / f64::from(TICK_HZ)) as f32;
    let stop = b.end.filter(|e| head.distance(origin) >= *e).map(|e| origin + dir * e);
    let head = stop.unwrap_or(head);
    Some(Sample { origin, head, dir, travelled: head.distance(origin), stop })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bc_proto::WeaponKind;

    fn beam(origin: Vec3, dir: Vec3, speed: f32) -> Beam {
        Beam {
            id: 1,
            shooter: 0,
            weapon: WeaponKind::BeamRifle,
            origin,
            velocity: dir * speed,
            spawn_tick: 100.0,
            ttl_ticks: 45.0,
            predicted: false,
            shot_seq: 1,
            key: 1,
            end: None,
            rebase: false,
        }
    }

    #[test]
    fn nothing_is_drawn_before_it_leaves_the_gun_or_behind_it() {
        let b = beam(Vec3::ZERO, Vec3::Z, 3_000.0);
        assert!(sample(&b, b.origin, b.spawn_tick, 99.5).is_none());
        let s = sample(&b, b.origin, b.spawn_tick, 100.0).unwrap();
        assert_eq!(s.head, Vec3::ZERO);
        let s = sample(&b, b.origin, b.spawn_tick, 101.0).unwrap();
        assert!((s.head.z - 100.0).abs() < 1e-3);
        assert!(sample(&b, b.origin, b.spawn_tick, 146.0).is_none());
    }

    #[test]
    fn a_beam_that_struck_a_suit_is_drawn_up_to_it() {
        let mut b = beam(Vec3::ZERO, Vec3::Z, 3_000.0);
        b.end = Some(150.0);
        let before = sample(&b, b.origin, b.spawn_tick, 101.0).unwrap();
        assert!(before.stop.is_none());
        let after = sample(&b, b.origin, b.spawn_tick, 103.0).unwrap();
        let at = after.stop.unwrap();
        assert!((at.z - 150.0).abs() < 1e-3 && (after.travelled - 150.0).abs() < 1e-3);
        assert_eq!(after.head, at);
    }
}
