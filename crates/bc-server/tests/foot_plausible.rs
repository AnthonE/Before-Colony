//! The walker (`bc_sim::foot`) is a pose the plaza believes: walked round Hub Gate's square in the
//! ring's town and along Bay Row into the test hall, every pose it sends, through the wire's
//! `PosePacket`, is taken.

use std::time::{Duration, Instant};

use bc_client_core::walker::{Guide, Walker};
use bc_client_core::{base, town};
use bc_proto::presence::{BASE_DECK, PersonPose, PosePacket, RING_DECK};
use bc_server::plaza::{Plaza, Verdict};
use bc_sim::DT;
use bc_sim::foot::DeckGround;
use glam::Vec3;

/// Ticks `w` along `route` on `ground`, sending the plaza its pose every second tick (15 a second,
/// as a client does) as pilot `id`, each heard `DT` apart from tick `n` on: the tick it ends at.
fn walk_to_the_plaza(
    plaza: &Plaza,
    id: u16,
    ground: &DeckGround,
    pose_of: fn(&Walker) -> PersonPose,
    w: &mut Walker,
    (route, facing): (Vec<Vec3>, Vec3),
    (t0, mut n): (Instant, u32),
) -> u32 {
    let mut g = Guide::new(route, Some(facing));
    let from = n;
    while !g.arrived() {
        let stride = g.steer(w, DT);
        w.step(ground, &stride, DT);
        n += 1;
        if n.is_multiple_of(2) {
            let mut buf = [0u8; 64];
            let len = PosePacket { seq: (n / 2) as u16, pose: pose_of(w) }.encode(&mut buf).unwrap();
            let sent = PosePacket::decode(&buf[..len]).unwrap();
            let now = t0 + Duration::from_secs_f32(n as f32 * DT);
            assert_eq!(plaza.accept(id, sent.seq, sent.pose, now, n), Verdict::Taken, "{:?}", sent.pose);
        }
        assert!(n - from < 30 * 120, "lost at {:?}", w.feet);
    }
    n
}

#[test]
fn a_walk_round_the_town_is_one_the_plaza_takes() {
    let plaza = Plaza::default();
    let mut w = town::out_of_the_lift(0);
    let start = town::pose_of(&w);
    plaza.enter_at(1, "Kai", RING_DECK, (start.s, start.x));
    let (t0, mut n) = (Instant::now(), 0);
    for spot in ["boulevard", "car", "lift"] {
        let way = town::route(spot, w.feet).unwrap_or_else(|| panic!("no way to {spot}"));
        n = walk_to_the_plaza(&plaza, 1, &town::GROUND, town::pose_of, &mut w, way, (t0, n));
    }
    assert!(n > 0);
}

#[test]
fn a_walk_along_bay_row_into_the_hall_is_one_the_plaza_takes() {
    let plaza = Plaza::default();
    let bay = 1;
    plaza.enter_base(1, "Kai", bay);
    let mut w = base::out_of_the_airlock(bay);
    assert_eq!(base::pose_of(&w).floor, BASE_DECK);
    let (t0, mut n) = (Instant::now(), 0);
    for spot in ["hall", "airlock"] {
        let way = base::route(spot, bay, w.feet).unwrap_or_else(|| panic!("no way to {spot}"));
        n = walk_to_the_plaza(&plaza, 1, &base::GROUND, base::pose_of, &mut w, way, (t0, n));
    }
    assert!(n > 0);
}
