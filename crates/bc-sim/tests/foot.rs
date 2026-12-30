//! The walker (`bc_sim::foot`), shared by the server and the pilot's own prediction: it stands without
//! drifting, stops at walls, steps up ledges, jumps as high as the deck's gravity lets it and lands
//! from a fall; and a tick is exactly four substeps.
#![allow(clippy::disallowed_types, clippy::disallowed_methods, clippy::disallowed_macros)]

use bc_sim::DT;
use bc_sim::colony::deck::RING;
use bc_sim::colony::town;
use bc_sim::foot::{DeckGround, HALF, STEP, SUBSTEP, Solid, Stride, Walker};
use glam::Vec3;

const TOWN: DeckGround = DeckGround { deck: RING };
const FORWARD: Stride = Stride { forward: 1.0, right: 0.0, run: false, jump: false };

/// On the boulevard's carriageway, well clear of everything: its feet `h` up, in the walker's frame.
fn boulevard(h: f32) -> Vec3 {
    Vec3::new(20.0, h, -town::deck_s(town::CELL * 30.5))
}

fn walk<W: Solid>(w: &mut Walker, on: &W, secs: f32, s: Stride) {
    for _ in 0..(secs / DT) as u32 {
        w.tick(on, &s);
    }
}

/// A floor, a ledge a stride steps up onto from z = 3, and a wall across at z = 6.
struct Ledge;

const RISE: f32 = STEP - 0.05;

impl Solid for Ledge {
    fn hits(&self, min: Vec3, max: Vec3) -> bool {
        min.y < 0.0 || (max.z > 3.0 && min.y < RISE) || max.z > 6.0
    }
}

#[test]
fn a_walker_stands_on_the_boulevard_without_drifting() {
    let mut w = Walker::at(boulevard(0.5), Vec3::X);
    walk(&mut w, &TOWN, 3.0, Stride::default());
    assert!(w.grounded && w.feet.y.abs() < 1e-3, "{:?}", w.feet);
    let still = w;
    walk(&mut w, &TOWN, 10.0, Stride::default());
    assert_eq!(w.feet, still.feet, "no drift");
    assert!(w.grounded);
}

#[test]
fn a_walker_steps_up_a_ledge_and_stops_at_a_wall() {
    let mut w = Walker::at(Vec3::new(0.0, 0.1, 0.0), Vec3::Z);
    walk(&mut w, &Ledge, 6.0, FORWARD);
    assert!((w.feet.y - RISE).abs() < 0.02 && w.grounded, "up on the ledge: {:?}", w.feet);
    assert!(w.feet.z + HALF <= 6.0 && w.feet.z + HALF > 5.95, "at the wall: {:?}", w.feet);
    assert_eq!(w.vel.z, 0.0, "stopped");
}

#[test]
fn a_walker_stops_at_a_buildings_wall() {
    let mut first = None;
    town::each_block_box(town::BlockId::new(31, 7), &mut |b| first = first.or(Some(b)));
    let b = first.expect("a building");
    let mut w = Walker::at(Vec3::new(b.x0 - 3.0, 0.1, -town::deck_s(0.5 * (b.t0 + b.t1))), Vec3::X);
    walk(&mut w, &TOWN, 4.0, FORWARD);
    assert!(w.feet.x + HALF <= b.x0 + 1e-3 && w.feet.x > b.x0 - 0.5, "at the wall: {:?} {b:?}", w.feet);
}

#[test]
fn a_jump_peaks_as_the_ring_s_gravity_says() {
    let mut w = Walker::at(boulevard(0.1), Vec3::X);
    walk(&mut w, &TOWN, 1.0, Stride::default());
    w.tick(&TOWN, &Stride { jump: true, ..Stride::default() });
    let mut top: f32 = 0.0;
    for _ in 0..60 {
        w.tick(&TOWN, &Stride::default());
        top = top.max(w.feet.y);
    }
    // v² / 2g at 1 g: 0.66 m.
    assert!(top > 0.6 && top < 0.7, "jumped {top} m");
    assert!(w.grounded && w.feet.y.abs() < 1e-3, "and landed: {:?}", w.feet);
}

#[test]
fn a_fall_lands_on_the_street() {
    let mut w = Walker::at(boulevard(12.0), Vec3::X);
    let mut fell = false;
    for _ in 0..120 {
        w.tick(&TOWN, &Stride::default());
        fell |= w.vel.y < -10.0;
    }
    assert!(fell, "it fell");
    assert!(w.grounded && w.feet.y.abs() < 1e-3 && w.vel.y == 0.0, "{w:?}");
}

#[test]
fn a_tick_is_four_substeps_to_the_bit() {
    let mut a = Walker::at(boulevard(0.4), Vec3::X);
    let mut b = a;
    for n in 0..600u32 {
        let st = Stride {
            forward: [1.0, 0.5, -0.3, 0.0][(n / 40 % 4) as usize],
            right: [0.0, 0.7, -1.0][(n / 70 % 3) as usize],
            run: n % 200 > 120,
            jump: n.is_multiple_of(90),
        };
        if n.is_multiple_of(50) {
            a.turn(0.4, 0.05);
            b.turn(0.4, 0.05);
        }
        a.tick(&TOWN, &st);
        for _ in 0..4 {
            b.step(&TOWN, &st, SUBSTEP);
        }
        assert_eq!(
            (a.feet.to_array().map(f32::to_bits), a.vel.to_array().map(f32::to_bits), a.grounded),
            (b.feet.to_array().map(f32::to_bits), b.vel.to_array().map(f32::to_bits), b.grounded),
            "tick {n}"
        );
    }
    assert!(a.feet.x != boulevard(0.0).x, "it went somewhere");
}
