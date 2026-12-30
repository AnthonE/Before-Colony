//! Strolling in the ring's town: an agent on foot walks out across a lift's square and back, with
//! the browser's own legs (`bc_client_core::walker`) on the ring's floor (`bc_client_core::town`),
//! so the server takes every step. The `flaneur` example and `bc-swarm --walkers` walk this way.

use bc_client_core::town::{GROUND, keep_round, out_of_the_lift, pose_of};
use bc_client_core::walker::{Stride, Walker};
use bc_proto::presence::PersonPose;

pub struct Stroll {
    start: f32,
    reach: f32,
    pub walker: Walker,
}

impl Stroll {
    /// Out of lift `lift`'s door, `aside` metres round the ring from its step, facing out across the
    /// square, to stroll `reach` metres and back.
    pub fn new(lift: u16, reach: f32, aside: f32) -> Self {
        let mut walker = out_of_the_lift(lift);
        walker.feet.z -= aside;
        keep_round(&mut walker);
        Self { start: walker.feet.x, reach, walker }
    }

    /// How far out across the square the walker is, m from where it started.
    pub fn out(&self) -> f32 {
        self.start - self.walker.feet.x
    }

    /// Walks on `dt` seconds (out to its reach, then back to the door, and again): the pose to send.
    pub fn step(&mut self, dt: f32) -> PersonPose {
        let away = self.walker.heading().x < 0.0;
        if (away && self.out() > self.reach) || (!away && self.out() < 0.0) {
            self.walker.turn(std::f32::consts::PI, 0.0);
        }
        self.walker.step(&GROUND, &Stride { forward: 1.0, ..Stride::default() }, dt);
        keep_round(&mut self.walker);
        pose_of(&self.walker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stroll_goes_out_across_the_square_and_comes_back() {
        for (k, lift) in (0..6).enumerate() {
            let mut s = Stroll::new(lift, 24.0, k as f32 * 2.0 - 5.0);
            let (mut far, mut back) = (0.0f32, f32::MAX);
            for _ in 0..60 * 30 {
                s.step(1.0 / 30.0);
                if s.out() > far {
                    (far, back) = (s.out(), s.out());
                }
                back = back.min(s.out());
            }
            assert!(far > 24.0 && back < 1.0, "lift {lift}: out {far}, back to {back}");
        }
    }
}
