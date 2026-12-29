//! Driving on the ring's floor: `bc_sim::car`'s bicycle model (shared with the server), and the driver
//! as the plaza has them.
//!
//! Headings are the walker's yaw (0 faces −s, round the ring; τ/4 faces +x, across it).

use bc_proto::presence::{PersonPose, RIDE_CAR, RING_DECK};

pub use bc_sim::car::{CAR, Drive, Spec, Vehicle, forward};

/// The driver of a vehicle, as the plaza has them.
pub trait DriverPose {
    fn pose(&self, pitch: f32) -> PersonPose;
}

impl DriverPose for Vehicle {
    fn pose(&self, pitch: f32) -> PersonPose {
        PersonPose {
            floor: RING_DECK,
            x: self.x,
            s: self.s,
            h: self.ground(),
            yaw: self.yaw,
            pitch,
            speed: self.speed.abs(),
            grounded: true,
            running: false,
            ride: RIDE_CAR,
            strike: false,
            heat: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn others_see_a_driver_in_a_car() {
        let v = Vehicle::new(9_000.0, 20.0, std::f32::consts::FRAC_PI_2);
        let p = v.pose(0.0);
        assert!(p.driving());
        assert_eq!((p.x, p.s, p.h), (v.x, v.s, v.ground()));
    }
}
