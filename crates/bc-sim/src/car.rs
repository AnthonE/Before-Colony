//! Driving on the ring's floor (`docs/FREE_ROAM.md`): a car on a bicycle model in the deck's
//! coordinates (`colony::deck`: `x` across the ring, `s` round it, any turn of it), against the
//! town's walls (`deck::solid`); kerbs it rides over, and the canal it doesn't drive into.
//!
//! Shared by the server and the driver's own prediction, as `foot` is: its trig goes through `math`
//! (libm), and a vehicle's whole state is its five fields, so a copy steps on exactly as the
//! original. [`Vehicle::step`] drives it a frame's worth (the client); [`Vehicle::tick`] one tick,
//! in [`SUBSTEPS`] fixed substeps.
//!
//! Headings are the walker's yaw (0 faces −s, round the ring; τ/4 faces +x, across it).

use glam::Vec3;

use crate::colony::deck;
use crate::colony::town;
use crate::math::{cos, sin, tan, wrap_tau};

/// Substeps in a tick ([`Vehicle::tick`]), each `DT / SUBSTEPS`: a frame's worth at 60 Hz.
pub const SUBSTEPS: u32 = 2;
/// A car scraping along a wall loses this share of its speed a second.
const SCRAPE: f32 = 1.5;
/// How nearly along a wall a car must be heading to scrape along it rather than knock into it: the
/// cosine of the angle between them (60°).
const GLANCE: f32 = 0.5;
/// How far a car turning out from flush against a wall is eased off it a step, m.
const EASE: f32 = 0.06;

/// How a car is built and handles: its size (m), wheelbase (m), top speed forward and
/// back (m/s), acceleration and braking (m/s²), the most its front wheel turns (rad) and how fast
/// (rad/s), and the driver's eye above the ground (m).
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub length: f32,
    pub width: f32,
    pub height: f32,
    pub wheelbase: f32,
    pub top: f32,
    pub reverse: f32,
    pub accel: f32,
    pub brake: f32,
    pub steer: f32,
    pub steer_rate: f32,
    pub eye: f32,
}

pub const CAR: Spec = Spec {
    length: 4.4,
    width: 1.8,
    height: 1.5,
    wheelbase: 2.7,
    top: 30.0,
    reverse: 6.0,
    accel: 4.0,
    brake: 9.0,
    steer: 0.6,
    steer_rate: 1.6,
    eye: 1.15,
};

/// The driver's hands and feet: throttle (+) or brake and reverse (−), steering (+ to the left),
/// the handbrake.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    pub throttle: f32,
    pub steer: f32,
    pub handbrake: bool,
}

/// A car on the ring's floor: everything a step reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vehicle {
    pub x: f32,
    pub s: f32,
    pub yaw: f32,
    /// Along its heading (back: negative), m/s.
    pub speed: f32,
    /// How far its front wheel is turned, rad.
    pub wheel: f32,
}

impl Vehicle {
    pub fn new(s: f32, x: f32, yaw: f32) -> Self {
        Self { x, s, yaw, speed: 0.0, wheel: 0.0 }
    }

    pub fn spec(&self) -> Spec {
        CAR
    }

    /// Its heading on the deck: `(dx, ds)`.
    pub fn forward(&self) -> (f32, f32) {
        forward(self.yaw)
    }

    /// Whether it fits at `(s, x)` heading `yaw`: three boxes down its length clear of the walls
    /// above kerb height, and none of its corners over the canal.
    pub fn fits(&self, s: f32, x: f32, yaw: f32) -> bool {
        let sp = self.spec();
        let (fx, fs) = forward(yaw);
        let half = 0.5 * sp.width;
        for k in [-1.0f32, 0.0, 1.0] {
            let along = k * (0.5 * sp.length - half);
            let (cx, cs) = (x + fx * along, s + fs * along);
            let min = Vec3::new(cx - half, 0.35, -cs - half);
            let max = Vec3::new(cx + half, sp.height, -cs + half);
            if self.hits(min, max) {
                return false;
            }
        }
        let (rx, rs) = (-fs, fx);
        [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].iter().all(|(a, b)| {
            let px = x + fx * a * 0.5 * sp.length + rx * b * half;
            let ps = s + fs * a * 0.5 * sp.length + rs * b * half;
            self.ground_at(ps, px) > -0.5
        })
    }

    /// Whether the box `min..max` (the walker's frame on the deck) touches anything of the town.
    fn hits(&self, min: Vec3, max: Vec3) -> bool {
        deck::solid(deck::RING, min, max)
    }

    /// The ground's height at `(s, x)`, m: the canal's bed is well under it.
    fn ground_at(&self, s: f32, x: f32) -> f32 {
        if town::ground_at(x, town::town_t(s)) == town::Ground::Water { -3.0 } else { 0.0 }
    }

    /// Drives one tick on: [`SUBSTEPS`] steps of `DT / SUBSTEPS`.
    pub fn tick(&mut self, d: &Drive) {
        for _ in 0..SUBSTEPS {
            self.step(d, crate::DT / SUBSTEPS as f32);
        }
    }

    /// Drives `dt` seconds on (at most a tenth of a second).
    pub fn step(&mut self, d: &Drive, dt: f32) {
        let sp = self.spec();
        let dt = dt.clamp(0.0, 0.1);
        // The wheel: less lock at speed.
        let lock = sp.steer / (1.0 + self.speed.abs() / 14.0);
        let want = d.steer.clamp(-1.0, 1.0) * lock;
        self.wheel += (want - self.wheel).clamp(-sp.steer_rate * dt, sp.steer_rate * dt);
        // Throttle, brakes, and the road's drag.
        let t = d.throttle.clamp(-1.0, 1.0);
        let mut a = if t > 0.0 {
            if self.speed < -0.1 {
                sp.brake * t
            } else {
                let r = self.speed / sp.top;
                sp.accel * t * (1.0 - r * r * r).max(0.0)
            }
        } else if t < 0.0 {
            if self.speed > 0.1 {
                sp.brake * t
            } else {
                sp.accel * t * (1.0 + self.speed / sp.reverse.max(0.1)).max(0.0)
            }
        } else {
            0.0
        };
        // Air (by the square of the speed) and the tyres.
        a -= self.speed * self.speed.abs() * 0.0012 + self.speed.signum() * 0.2;
        // (At rest it holds the car where it is: a brake never pushes.)
        if d.handbrake {
            a = if self.speed == 0.0 { 0.0 } else { a - self.speed.signum() * sp.brake };
        }
        let before = self.speed;
        self.speed += a * dt;
        // Braking stops it; it doesn't run it backwards (that takes another moment on the pedal).
        if before * self.speed < 0.0 {
            self.speed = 0.0;
        }
        if self.speed.abs() < 0.05 && t == 0.0 {
            self.speed = 0.0;
        }
        // The bicycle: it turns as fast as its speed and its wheel say.
        let turn = self.speed / sp.wheelbase * tan(self.wheel);
        let yaw = self.yaw + turn * dt;
        let (fx, fs) = forward(yaw);
        let (x, s) = (self.x + fx * self.speed * dt, self.s + fs * self.speed * dt);
        if self.fits(s, x, yaw) {
            (self.x, self.s, self.yaw) = (x, s, wrap_tau(yaw));
        } else if let Some((x, s, yaw)) = self.slid(x, s, yaw) {
            // A glancing touch: it scrapes along what it touched, slower for it.
            (self.x, self.s, self.yaw) = (x, s, wrap_tau(yaw));
            self.speed *= 1.0 - (SCRAPE * dt).min(1.0);
        } else {
            // A knock: it stops dead, bounced back a little.
            self.speed *= -0.2;
        }
    }

    /// Where a step to `(x, s)` at `yaw` that doesn't fit ends up if it's a glancing one: along
    /// whichever of the two ways the walls run (round the floor, or across it) it's mostly going,
    /// with the turn it asked for or, flush against the wall where that can't be had, without it or
    /// eased a hand's breadth off the wall. None if it's driving into the thing (within
    /// [`GLANCE`] of square on), or nothing of the kind fits: a knock.
    fn slid(&self, x: f32, s: f32, yaw: f32) -> Option<(f32, f32, f32)> {
        let (fx, fs) = forward(yaw);
        // The way it's mostly going first: along `s` with `x` held, or along `x`.
        let (round, across) = ((self.x, s, fs.abs(), true), (x, self.s, fx.abs(), false));
        let ways = if fs.abs() >= fx.abs() { [round, across] } else { [across, round] };
        for (nx, ns, share, along_s) in ways {
            if share < GLANCE {
                continue;
            }
            if self.fits(ns, nx, yaw) {
                return Some((nx, ns, yaw));
            }
            // Turning out from flush against it: the turn, a little clear of the wall either way.
            for off in [EASE, -EASE] {
                let (ex, es) = if along_s { (nx + off, ns) } else { (nx, ns + off) };
                if self.fits(es, ex, yaw) {
                    return Some((ex, es, yaw));
                }
            }
            if self.fits(ns, nx, self.yaw) {
                return Some((nx, ns, self.yaw));
            }
        }
        None
    }

    /// Where its wheels stand, m (the kerb when it's up one).
    pub fn ground(&self) -> f32 {
        self.ground_at(self.s, self.x).max(0.0)
    }

    /// Where its driver gets out, `(x, s)`: beside it on the left, or, if something stands there (a
    /// lamp post, a tree), on the right, or behind it.
    pub fn door_spot(&self) -> (f32, f32) {
        let (fx, fs) = self.forward();
        let side = 0.5 * self.spec().width + 0.7;
        let back = 0.5 * self.spec().length + 0.7;
        // Left of the heading: the walker frame's heading turned a quarter.
        let spots = [(fs * side, -fx * side), (-fs * side, fx * side), (-fx * back, -fs * back)];
        let free = |(dx, ds): (f32, f32)| {
            let (x, s) = (self.x + dx, self.s + ds);
            let h = self.ground_at(s, x).max(0.0) + 0.05;
            // (Never out into the canal: its bed isn't walked.)
            self.ground_at(s, x) > -0.5
                && !self.hits(Vec3::new(x - 0.3, h, -s - 0.3), Vec3::new(x + 0.3, h + 1.8, -s + 0.3))
        };
        let (dx, ds) = spots.into_iter().find(|d| free(*d)).unwrap_or(spots[0]);
        (self.x + dx, self.s + ds)
    }
}

/// A heading's direction on the deck, `(dx, ds)`: the walker frame's `(sin, 0, cos)` with
/// `s` = −z.
pub fn forward(yaw: f32) -> (f32, f32) {
    (sin(yaw), -cos(yaw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colony::deck::{DECKS, RING};
    use core::f32::consts::{FRAC_PI_2, PI};

    const DT: f32 = 1.0 / 60.0;

    /// On the boulevard's carriageway, heading the way `s` grows (yaw π: −z is +s).
    fn on_the_boulevard() -> Vehicle {
        Vehicle::new(town::deck_s(town::CELL * 30.5), 20.0, PI)
    }

    #[test]
    fn a_car_gets_up_to_speed_and_stops() {
        let mut v = on_the_boulevard();
        for _ in 0..(20.0 / DT) as u32 {
            v.step(&Drive { throttle: 1.0, ..Drive::default() }, DT);
        }
        assert!(v.speed > 24.0 && v.speed <= 30.0, "{} m/s", v.speed);
        assert!(v.s > on_the_boulevard().s + 300.0, "it went +s: {}", v.s);
        assert!((v.x - 20.0).abs() < 0.01, "straight: {}", v.x);
        let mut stopped = 0.0;
        for k in 0..(10.0 / DT) as u32 {
            v.step(&Drive { throttle: -1.0, ..Drive::default() }, DT);
            if v.speed == 0.0 && stopped == 0.0 {
                stopped = k as f32 * DT;
            }
            if stopped > 0.0 {
                break;
            }
        }
        assert!(stopped > 0.0 && stopped < 5.0, "braked to a stop in {stopped} s");
        // Held on the brake, it backs up, slowly.
        for _ in 0..(5.0 / DT) as u32 {
            v.step(&Drive { throttle: -1.0, ..Drive::default() }, DT);
        }
        assert!(v.speed < 0.0 && v.speed >= -6.0, "{}", v.speed);
    }

    #[test]
    fn it_turns_the_way_its_wheel_says() {
        let mut v = on_the_boulevard();
        v.speed = 8.0;
        for _ in 0..(2.0 / DT) as u32 {
            v.step(&Drive { throttle: 0.2, steer: 1.0, ..Drive::default() }, DT);
        }
        // The yaw grows turning left: from +s (yaw π), towards −x.
        assert!(v.yaw > PI + 0.5, "it turned left: {}", v.yaw);
        assert!(v.x < 20.0 - 2.0, "towards −x: {}", v.x);
        assert!(v.fits(v.s, v.x, v.yaw), "never inside a wall: {v:?}");
    }

    #[test]
    fn a_car_drives_the_rings_boulevard_round_the_seam_and_stops_at_the_towns_walls() {
        let round = DECKS[RING as usize].round();
        // On the boulevard's carriageway a little short of where the deck's `s` wraps, heading the
        // way `s` grows (yaw π: −z is +s).
        let mut v = Vehicle::new(round - 60.0, 20.0, PI);
        for _ in 0..(12.0 / DT) as u32 {
            v.step(&Drive { throttle: 1.0, ..Drive::default() }, DT);
        }
        assert!(v.s > round + 60.0 && v.speed > 20.0, "on past the seam: s {} at {} m/s", v.s, v.speed);
        assert!((v.x - 20.0).abs() < 0.01, "straight: {}", v.x);
        // Across the boulevard into a block's building: stopped at its wall, never inside it.
        let b = {
            let mut first = None;
            town::each_block_box(town::BlockId::new(31, 7), &mut |b| first = first.or(Some(b)));
            first.expect("a building")
        };
        let s = town::deck_s(0.5 * (b.t0 + b.t1));
        let mut v = Vehicle::new(s, 20.0, FRAC_PI_2);
        for _ in 0..(15.0 / DT) as u32 {
            v.step(&Drive { throttle: 1.0, ..Drive::default() }, DT);
        }
        assert!(v.x + 0.5 * v.spec().length <= b.x0 + 1e-3 && v.x > b.x0 - 6.0, "at the wall: {v:?} {b:?}");
        // Its driver gets out on the floor beside it; and it doesn't drive into the canal.
        let (dx, ds) = v.door_spot();
        assert!((libm::hypotf(dx - v.x, ds - v.s) - 1.6).abs() < 0.01);
        let mid = 0.5 * (town::CANAL.0 + town::CANAL.1);
        let mut v = Vehicle::new(town::deck_s(town::CELL * 30.5), mid - 30.0, FRAC_PI_2);
        for _ in 0..(10.0 / DT) as u32 {
            v.step(&Drive { throttle: 1.0, ..Drive::default() }, DT);
        }
        assert!(v.x < town::CANAL.0, "short of the water: {}", v.x);
    }

    #[test]
    fn a_car_that_touches_a_wall_at_a_glance_scrapes_along_it_and_can_steer_off() {
        let b = {
            let mut first = None;
            town::each_block_box(town::BlockId::new(31, 7), &mut |b| first = first.or(Some(b)));
            first.expect("a building")
        };
        // Along the building's front, nose a little into it (20° off its line), throttle down.
        let s = town::deck_s(b.t0 + 20.0);
        let x = b.x0 - 4.0;
        let mut v = Vehicle::new(s, x, core::f32::consts::PI - 0.35);
        let mut touched = None;
        for n in 0..(6.0 / DT) as u32 {
            let before = v;
            v.step(&Drive { throttle: 1.0, ..Drive::default() }, DT);
            assert!(v.fits(v.s, v.x, v.yaw), "in the wall: {v:?}");
            // (Stopped short of where it was going: the wall.)
            if touched.is_none() && n > 2 && (v.x - before.x).abs() < 1e-5 {
                touched = Some(v);
            }
        }
        let at = touched.expect("it never met the wall");
        assert!(at.x > x + 0.5, "it met the wall where it was: {at:?}");
        assert!(v.s - at.s > 6.0 && v.speed > 2.0, "wedged: {v:?} from {at:?}");
        // The wheel over, away from the wall: it comes off it.
        for _ in 0..(3.0 / DT) as u32 {
            v.step(&Drive { throttle: 0.6, steer: -1.0, ..Drive::default() }, DT);
        }
        let off_a = (v.x - at.x).abs();
        let mut w = Vehicle { speed: v.speed, ..at };
        for _ in 0..(3.0 / DT) as u32 {
            w.step(&Drive { throttle: 0.6, steer: 1.0, ..Drive::default() }, DT);
        }
        assert!(off_a.max((w.x - at.x).abs()) > 1.5, "it never left the wall: {v:?} {w:?}");
    }

    #[test]
    fn the_driver_gets_out_beside_it() {
        let v = on_the_boulevard();
        let (x, s) = v.door_spot();
        assert!((libm::hypotf(x - v.x, s - v.s) - 1.6).abs() < 0.01);
    }

    #[test]
    fn a_copy_seeded_from_its_five_fields_drives_on_to_the_bit() {
        let mut v = on_the_boulevard();
        for n in 0..900u32 {
            let d = Drive {
                throttle: [1.0, 0.6, -1.0, 0.0][(n / 120 % 4) as usize],
                steer: [0.0, 0.8, -0.5][(n / 90 % 3) as usize],
                handbrake: n % 300 > 280,
            };
            let Vehicle { x, s, yaw, speed, wheel } = v;
            let mut copy = Vehicle { x, s, yaw, speed, wheel };
            v.tick(&d);
            copy.tick(&d);
            let bits = |v: &Vehicle| [v.x, v.s, v.yaw, v.speed, v.wheel].map(f32::to_bits);
            assert_eq!(bits(&v), bits(&copy), "tick {n}");
        }
        assert!(v.s != on_the_boulevard().s, "it went somewhere");
    }

    #[test]
    fn the_handbrake_stops_a_car_and_holds_it_there() {
        for throttle in [0.0, 1.0] {
            let mut v = Vehicle { speed: 8.0, ..on_the_boulevard() };
            let held = Drive { throttle, handbrake: true, ..Drive::default() };
            for _ in 0..90 {
                v.tick(&held);
            }
            let stopped = v;
            for _ in 0..300 {
                v.tick(&held);
            }
            assert_eq!((v.speed, v.x, v.s), (0.0, stopped.x, stopped.s), "crept, throttle {throttle}");
        }
    }
}
