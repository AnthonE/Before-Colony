//! On foot and at the wheel in the ring's town (`docs/FREE_ROAM.md`): down a spoke's lift to Hub
//! Gate's square, the walker on `bc_sim::foot::DeckGround` in the ring's deck's frame, `(x, h, −s)`
//! (`bc_sim::colony::deck`), under its 1 g, all the way round the ring; a car taken from the street,
//! on `bc_sim::car`'s bicycle model against the town's walls; their pose as the plaza has it; the
//! lifts' doors to ride back up by; and the routes a guide walks a pilot along (the dev hooks).

use glam::Vec3;

use crate::vehicle::{DriverPose, Vehicle};
use crate::walker::Walker;
use bc_proto::presence::{PersonPose, RING_DECK};
use bc_sim::colony::deck::{self, DECKS, DeckPos, RING};
use bc_sim::colony::{street, town};

pub use bc_sim::foot::DeckGround;

/// The ring's floor, to walk.
pub const GROUND: DeckGround = DeckGround { deck: RING };
/// How near its step a pilot uses a lift from, looking at its door, m (the server takes them up
/// within 8 m of it).
pub const LIFT_USE: f32 = 4.0;
/// How near a car's side a pilot takes it from, m.
pub const CAR_USE: f32 = 2.6;

/// Round the ring at its floor, m.
pub fn round() -> f32 {
    DECKS[RING as usize].round()
}

/// Where a new pilot wakes: a few steps out of Hub Gate's lift, clear of its pier, the boulevard rising
/// ahead of them round the ring, its rank of cabs at the kerb and the people hailing past it, and the
/// First Argo standing over the square. Across the ring and round it from the lift's middle, m (past its
/// near pier, so nothing of it is in the view), and the way they face, radians left of the way −t.
const WAKE: (f32, f32) = (-50.0, -15.5);
const WAKE_YAW: f32 = 0.16;

pub fn first_light() -> Walker {
    let ahead = Vec3::new(WAKE_YAW.sin(), 0.0, WAKE_YAW.cos());
    let at = DeckPos::new(RING, WAKE.0, town::deck_s(town::lift_t(0) + WAKE.1), 0.0);
    let mut w = Walker::at(at.walker(), ahead);
    w.grounded = true;
    w
}

/// Just out of lift `k`'s door onto its square, facing out across it (fore, −x).
pub fn out_of_the_lift(k: u16) -> Walker {
    let (x, t) = town::out_of_the_lift(k);
    let mut w = Walker::at(DeckPos::new(RING, x, town::deck_s(t), 0.0).walker(), -Vec3::X);
    w.grounded = true;
    w
}

/// Back where they logged out down in the town, as the place's `wake` says (`town::pack_spot`):
/// standing there, facing fore.
pub fn woken(w: &bc_econ::wire::Wake) -> Walker {
    let (x, t) = town::unpack_spot((w.x, w.s));
    let mut walker = Walker::at(DeckPos::new(RING, x, town::deck_s(t), 0.0).walker(), -Vec3::X);
    walker.grounded = true;
    walker
}

/// Where a walker's feet are on the ring's floor (`s` in its round).
pub fn feet(w: &Walker) -> DeckPos {
    DeckPos::from_walker(RING, w.feet).wrapped()
}

/// Keeps a walker's `s` within the ring's round as they walk on round it: true if it wrapped (a
/// guide's waypoints are a turn off then).
pub fn keep_round(w: &mut Walker) -> bool {
    let round = round();
    let s = -w.feet.z;
    if (0.0..round).contains(&s) {
        return false;
    }
    w.feet.z = -DeckPos::new(RING, 0.0, s, 0.0).wrapped().s;
    true
}

/// A walker in the town, as the plaza has them (`bc_proto::presence`, [`RING_DECK`]).
pub fn pose_of(w: &Walker) -> PersonPose {
    let at = feet(w);
    let flat = Vec3::new(w.vel.x, 0.0, w.vel.z).length();
    PersonPose {
        floor: RING_DECK,
        x: at.x,
        s: at.s,
        h: at.h,
        yaw: w.yaw,
        pitch: w.pitch,
        speed: flat,
        grounded: w.grounded,
        running: flat > 5.0,
        ride: 0,
        strike: false,
        heat: 0,
    }
}

/// A car's driver in the town, as the plaza has them.
pub fn pose_driving(v: &Vehicle) -> PersonPose {
    let p = v.pose(0.0);
    PersonPose { s: DeckPos::new(RING, p.x, p.s, 0.0).wrapped().s, ..p }
}

/// The lift whose door a walker can use: by its step, looking at its door.
pub fn lift_in_view(w: &Walker) -> Option<u16> {
    let at = feet(w);
    (0..town::LIFTS).find(|k| {
        let (x, t) = town::out_of_the_lift(*k);
        let ds = deck::round_from(RING, at.s, town::deck_s(t));
        let near = (at.x - x).hypot(ds) <= LIFT_USE;
        // The door is a pace back (+x) from the step, at head height.
        let (dx, _) = town::lift_door(*k);
        let to_door = Vec3::new(dx - at.x, 1.5 - at.h - bc_sim::foot::EYE, -ds);
        near && w.look().dot(to_door.normalize_or_zero()) > 0.5
    })
}

/// The way home from `at`, looking along `yaw` (the walker's): how far the nearest lift's door is,
/// m, and an arrow to it as seen from there ("↑" ahead, "→" to the right).
pub fn way_to_a_lift(at: DeckPos, yaw: f32) -> (f32, char) {
    way_to_lift(at, yaw, None)
}

/// The same to lift `k`'s door (`None`: whichever is nearest).
pub fn way_to_lift(at: DeckPos, yaw: f32, k: Option<u16>) -> (f32, char) {
    let (mut best, mut to) = (f32::MAX, (0.0, 0.0));
    for k in k.map_or(0..town::LIFTS, |k| k % town::LIFTS..k % town::LIFTS + 1) {
        let (x, t) = town::out_of_the_lift(k);
        let (dx, ds) = (x - at.x, deck::round_from(RING, at.s, town::deck_s(t)));
        if dx.hypot(ds) < best {
            (best, to) = (dx.hypot(ds), (dx, ds));
        }
    }
    // The walker's frame: +x across, −z the way `s` grows; yaw 0 looks along +z, and grows turning
    // left.
    let bearing = to.0.atan2(-to.1) - yaw;
    let turn = bearing.rem_euclid(std::f32::consts::TAU);
    const ARROWS: [char; 8] = ['↑', '↖', '←', '↙', '↓', '↘', '→', '↗'];
    let k = ((turn / std::f32::consts::FRAC_PI_4) + 0.5) as usize % 8;
    (best, ARROWS[k])
}

/// How far the radar sees, m.
pub const RADAR: f32 = 190.0;

/// The radar of a pilot at `at` facing `yaw`: the blocks, the canal and the lifts within
/// [`RADAR`], the Watch's cars `after` them, the people `hailing` a ride, and where they're bound
/// (their fare's lift `fare`; else the nearest of those hailing; else the nearest lift). Everything
/// from the pilot, to the half metre.
pub fn radar(
    at: DeckPos,
    yaw: f32,
    after: &[Vehicle],
    fare: Option<u16>,
    hailing: &[street::Rider],
) -> crate::page::Radar {
    use town::BlockUse;
    let t = town::town_t(at.s);
    let q = |v: f32| (v * 2.0).round() * 0.5;
    let mut blocks = Vec::new();
    let (first, last) =
        (((t - RADAR) / town::CELL).floor() as i32, ((t + RADAR) / town::CELL).floor() as i32);
    for c in first..=last {
        let cell = c.rem_euclid(i32::from(town::CELLS)) as u16;
        // (The cell's own `t` to the pilot's turn of the ring.)
        let turn = (c - i32::from(cell)) as f32 * town::CELL - t;
        for column in 0..town::COLUMNS {
            let id = town::BlockId::new(cell, column);
            let r = town::block_rect(id);
            if r.x1 < at.x - RADAR || r.x0 > at.x + RADAR {
                continue;
            }
            let kind = match town::block_use(id) {
                BlockUse::Built => 0.0,
                BlockUse::Park => 1.0,
                BlockUse::Square => 2.0,
                BlockUse::Frames | BlockUse::Place(_) => 3.0,
            };
            blocks.push([q(r.x0 - at.x), q(r.x1 - at.x), q(r.t0 + turn), q(r.t1 + turn), kind]);
        }
        // The canal's water, between the cross streets' bridges.
        if town::CANAL.1 > at.x - RADAR && town::CANAL.0 < at.x + RADAR {
            let r = town::block_rect(town::BlockId::new(cell, 0));
            blocks.push([
                q(town::CANAL.0 - at.x),
                q(town::CANAL.1 - at.x),
                q(r.t0 + turn),
                q(r.t1 + turn),
                4.0,
            ]);
        }
    }
    let from = |x: f32, s: f32| [q(x - at.x), q(deck::round_from(RING, at.s, s))];
    let door = |k: u16| {
        let (x, lt) = town::out_of_the_lift(k);
        from(x, town::deck_s(lt))
    };
    let far = |p: &[f32; 2]| p[0].hypot(p[1]);
    let lifts: Vec<[f32; 2]> = (0..town::LIFTS).map(door).filter(|p| far(p) <= RADAR * 1.2).collect();
    let nearest = |it: &mut dyn Iterator<Item = [f32; 2]>| it.min_by(|a, b| far(a).total_cmp(&far(b)));
    let hailing: Vec<[f32; 2]> = hailing.iter().map(|r| from(r.x, town::deck_s(r.t))).collect();
    let goal = fare
        .map(door)
        .or_else(|| nearest(&mut hailing.iter().copied()))
        .or_else(|| nearest(&mut (0..town::LIFTS).map(door)));
    let fare = fare.is_some() || !hailing.is_empty();
    crate::page::Radar {
        yaw: (yaw * 50.0).round() / 50.0,
        blocks,
        lifts,
        watch: after.iter().map(|v| from(v.x, v.s)).filter(|p| far(p) <= RADAR * 2.0).collect(),
        hailing: hailing.into_iter().filter(|p| far(p) <= RADAR).collect(),
        goal: goal.unwrap_or_default(),
        fare,
    }
}

/// The district round the ring at `s`, and its name on the signs.
pub fn district_at(s: f32) -> (u16, &'static str) {
    let d = town::cell_at(town::town_t(s)) / town::CELLS_PER_DISTRICT;
    (d, town::district(d).name)
}

/// How far into the next district a pilot is before they're said to be in it, m.
const WELL_IN: f32 = 20.0;

/// The district a pilot at `s` is in, having `last` been in another: the next one's only once
/// they're [`WELL_IN`] m into it (a lift's square lies across the line between two, and would
/// say one and then the other at every step).
pub fn district_from(s: f32, last: Option<u16>) -> (u16, &'static str) {
    let here = district_at(s);
    match last {
        Some(d)
            if d != here.0
                && (district_at(s - WELL_IN).0 != here.0 || district_at(s + WELL_IN).0 != here.0) =>
        {
            (d, town::district(d).name)
        }
        _ => here,
    }
}

/// A car for the taking near `at` (the walker's feet): the nearest within [`CAR_USE`] of its side,
/// of the kerbs' parked cars ([`each_parked`], but those `taken` already) and the ones the pilot
/// `left` where they got out (for those, which of them).
pub fn car_at_hand(at: DeckPos, taken: &[(i32, i32)], left: &[Vehicle]) -> Option<(Vehicle, Option<usize>)> {
    cars_at_hand(at, taken, left).into_iter().min_by(|a, b| a.2.total_cmp(&b.2)).map(|(v, k, _)| (v, k))
}

/// Every car [`car_at_hand`] could give, with how far from its side each is, m.
pub fn cars_at_hand(
    at: DeckPos,
    taken: &[(i32, i32)],
    left: &[Vehicle],
) -> Vec<(Vehicle, Option<usize>, f32)> {
    let mut near = Vec::new();
    let mut offer = |v: Vehicle, k: Option<usize>| {
        let ds = deck::round_from(RING, at.s, v.s);
        let (fx, fs) = v.forward();
        // How far from its box: along it, and across.
        let along = ((at.x - v.x) * fx - ds * fs).abs() - 0.5 * v.spec().length;
        let across = ((at.x - v.x) * -fs - ds * fx).abs() - 0.5 * v.spec().width;
        let d = along.max(0.0).hypot(across.max(0.0));
        if d <= CAR_USE {
            near.push((v, k, d));
        }
    };
    each_parked(at.x, at.s, 12.0, |v| {
        if !taken.contains(&parked_id(&v)) {
            offer(v, None);
        }
    });
    for (k, v) in left.iter().enumerate() {
        offer(*v, Some(k));
    }
    near
}

/// How squarely a pilot must look at a thing in reach for E to take it over one nearer: the
/// cosine off their look, across the floor.
pub const AIM: f32 = 0.6;

/// How squarely `look` (a walker's, in the deck's frame) from `at` faces the point `(x, s)` on
/// the ring's floor: the cosine off it across the floor (1: dead ahead, −1: behind).
pub fn facing(at: DeckPos, look: Vec3, x: f32, s: f32) -> f32 {
    let ds = deck::round_from(RING, at.s, s);
    let to = Vec3::new(x - at.x, 0.0, -ds).normalize_or_zero();
    Vec3::new(look.x, 0.0, look.z).normalize_or_zero().dot(to)
}

/// Of the things in reach (each with how far it is, m, and how squarely it's looked at, a cosine),
/// the one E takes: the one looked at most squarely, if any is within [`AIM`] of the look; else
/// the nearest. So E does what the pilot looks at, not what happens to stand nearest.
pub fn pick<T>(things: impl IntoIterator<Item = (T, f32, f32)>) -> Option<T> {
    let mut looked: Option<(T, f32)> = None;
    let mut nearest: Option<(T, f32)> = None;
    for (thing, far, square) in things {
        if square >= AIM {
            if looked.as_ref().is_none_or(|(_, b)| square > *b) {
                looked = Some((thing, square));
            }
        } else if nearest.as_ref().is_none_or(|(_, b)| far < *b) {
            nearest = Some((thing, far));
        }
    }
    looked.or(nearest).map(|(t, _)| t)
}

pub use bc_sim::colony::street::{BAY, BAYS_PER_CELL};

/// The cars parked at the kerbs of the streets between the town's columns, within `reach` m of
/// `(x, s)`: `bc_sim::colony::street::each_parked`'s, a closed form of the place, the same on every
/// screen. Each is a [`Vehicle`] standing where it is, in the deck's `s` nearest the asker's.
pub fn each_parked(x: f32, s: f32, reach: f32, mut f: impl FnMut(Vehicle)) {
    let t = town::town_t(s);
    // The square round the reach, a bay over, and then the reach itself.
    let (x0, x1, t0, t1) = (x - reach - 1.0, x + reach + 1.0, t - reach - BAY, t + reach + BAY);
    bc_sim::colony::street::each_parked(x0, x1, t0, t1, &mut |p| {
        let ps = s + (p.t - t);
        if (p.x - x).hypot(ps - s) <= reach {
            f(Vehicle::new(ps, p.x, p.yaw));
        }
    });
}

/// Which kerb's bay a [`Vehicle`] from [`each_parked`] stands in (`bc_sim::colony::street::kerb`), if
/// it stands in one: how the server names it.
pub fn kerb_of(v: &Vehicle) -> Option<u32> {
    bc_sim::colony::street::kerb_at(v.x, town::town_t(v.s))
}

/// The car parked in bay `kerb` (`bc_sim::colony::street::kerb`) as [`each_parked`] has it, if one is
/// (its `s` within the ring's deck's round).
pub fn parked_car(kerb: u32) -> Option<Vehicle> {
    let p = bc_sim::colony::street::parked(kerb)?;
    Some(Vehicle::new(town::deck_s(p.t), p.x, p.yaw))
}

/// Which parked car a [`Vehicle`] from [`each_parked`] is: its street and side, and its bay round
/// the ring (so a client can leave out the one its pilot drove off in).
pub fn parked_id(v: &Vehicle) -> (i32, i32) {
    let bay = (town::wrap(town::town_t(v.s)) / BAY).floor() as i32;
    ((v.x * 2.0).round() as i32, bay)
}

/// The cars near a pilot that their own car and their legs meet: the kerbs' parked ones (but those
/// taken), the ones left about, and the traffic's where the tick has it. Gathered once a frame; each
/// car is three circles down its length.
#[derive(Clone, Debug, Default)]
pub struct Obstacles {
    /// Each car's middle (`x`, and `s` in the asker's turn of the ring), heading, and whether it's
    /// one of the traffic's (moving: nothing on foot is stopped by those).
    cars: Vec<(f32, f32, f32, bool)>,
    /// Each lamp's post and tree's trunk: its middle (`x`, and `s` in the asker's turn of the
    /// ring) and half how thick it is, m.
    posts: Vec<(f32, f32, f32)>,
}

/// A car's circles: their radius, and how far along its length from its middle the outer two are, m.
const CAR_CIRCLE: (f32, f32) = (0.95, 1.3);

impl Obstacles {
    /// The cars within `reach` m of `at`: the kerbs' (but those `taken`), the ones `left` about, and
    /// the `traffic`'s where this client has them (`crate::traffic`).
    pub fn gather(
        &mut self,
        at: DeckPos,
        reach: f32,
        taken: &[(i32, i32)],
        left: &[Vehicle],
        traffic: &[crate::traffic::Shown],
    ) {
        self.cars.clear();
        let cars = &mut self.cars;
        each_parked(at.x, at.s, reach, |v| {
            if !taken.contains(&parked_id(&v)) {
                cars.push((v.x, v.s, v.yaw, false));
            }
        });
        for v in left {
            let s = at.s + deck::round_from(RING, at.s, v.s);
            if (v.x - at.x).hypot(s - at.s) <= reach {
                cars.push((v.x, s, v.yaw, false));
            }
        }
        let t = town::town_t(at.s);
        // The lamps and the trees of the cells in reach.
        self.posts.clear();
        let posts = &mut self.posts;
        let (first, last) =
            (((t - reach) / town::CELL).floor() as i32, ((t + reach) / town::CELL).floor() as i32);
        for c in first..=last {
            let cell = c.rem_euclid(i32::from(town::CELLS)) as u16;
            // (The cell's own `t` to the asker's turn of the ring.)
            let turn = (c - i32::from(cell)) as f32 * town::CELL;
            crate::town_mesh::each_post(cell, &mut |x, pt, r| {
                let pt = pt + turn;
                if (x - at.x).abs() <= reach && (pt - t).abs() <= reach {
                    posts.push((x, at.s + (pt - t), r));
                }
            });
        }
        for c in traffic {
            let s = at.s + deck::round_from(RING, at.s, c.s);
            if (c.car.x - at.x).abs() <= reach && (s - at.s).abs() <= reach {
                cars.push((c.car.x, s, c.car.yaw, true));
            }
        }
    }

    fn circles(x: f32, s: f32, yaw: f32) -> [(f32, f32); 3] {
        let (fx, fs) = bc_sim::car::forward(yaw);
        [-1.0f32, 0.0, 1.0].map(|k| (x + fx * k * CAR_CIRCLE.1, s + fs * k * CAR_CIRCLE.1))
    }

    /// Whether a car at `v` runs into any of them: a car, or a post.
    pub fn blocks_car(&self, v: &Vehicle) -> bool {
        self.meets_a_post(v) || self.meets_a_car(v)
    }

    /// Whether a car at `v` is in a lamp's post or a tree's trunk.
    fn meets_a_post(&self, v: &Vehicle) -> bool {
        let mine = Self::circles(v.x, v.s, v.yaw);
        self.posts.iter().any(|(x, s, r)| {
            let s = v.s + deck::round_from(RING, v.s, *s);
            mine.iter().any(|(mx, ms)| (x - mx).hypot(s - ms) < CAR_CIRCLE.0 + r)
        })
    }

    /// Whether a car at `v` is in another car.
    pub fn meets_a_car(&self, v: &Vehicle) -> bool {
        let mine = Self::circles(v.x, v.s, v.yaw);
        let reach = 2.0 * CAR_CIRCLE.0;
        self.cars.iter().any(|(x, s, yaw, _)| {
            // (The asker's turn of the ring, whichever the car's `s` is in.)
            let s = v.s + deck::round_from(RING, v.s, *s);
            (x - v.x).abs() < 6.0
                && (s - v.s).abs() < 6.0
                && Self::circles(*x, s, *yaw)
                    .iter()
                    .any(|(ox, os)| mine.iter().any(|(mx, ms)| (ox - mx).hypot(os - ms) < reach))
        })
    }

    /// Whether a walker's box `min..max` (the deck's walker frame, `(x, h, −s)`) is in one of the
    /// cars standing about (the traffic's are no wall to anyone on foot).
    pub fn hits(&self, min: Vec3, max: Vec3) -> bool {
        if min.y > 1.45 {
            return false;
        }
        let (s0, s1) = (-max.z, -min.z);
        let post = self.posts.iter().any(|(x, s, r)| {
            let s = s0 + deck::round_from(RING, s0, *s);
            let (dx, ds) = (x - x.clamp(min.x, max.x), s - s.clamp(s0, s1));
            dx * dx + ds * ds < r * r
        });
        post || self.cars.iter().filter(|c| !c.3).any(|(x, s, yaw, _)| {
            let s = s0 + deck::round_from(RING, s0, *s);
            Self::circles(*x, s, *yaw).iter().any(|(cx, cs)| {
                let (dx, ds) = (cx - cx.clamp(min.x, max.x), cs - cs.clamp(s0, s1));
                dx * dx + ds * ds < CAR_CIRCLE.0 * CAR_CIRCLE.0
            })
        })
    }

    pub fn len(&self) -> usize {
        self.cars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cars.is_empty()
    }
}

/// The ring's floor with the cars standing on it, to walk: the town's walls, and the cars'.
pub struct Street<'a>(pub &'a Obstacles);

impl bc_sim::foot::Solid for Street<'_> {
    fn hits(&self, min: Vec3, max: Vec3) -> bool {
        bc_sim::foot::Solid::hits(&GROUND, min, max) || self.0.hits(min, max)
    }

    fn gravity(&self, feet: Vec3) -> f32 {
        bc_sim::foot::Solid::gravity(&GROUND, feet)
    }
}

/// Drives `v` on `dt` s among `cars`: as `Vehicle::step`, but a step into another car, a lamp's
/// post or a tree is a knock, as a wall square on is (it stops dead, bounced back a little). One
/// already in another (the traffic drove into it) drives on out. True if it knocked a car.
pub fn drive(v: &mut Vehicle, d: &bc_sim::car::Drive, dt: f32, cars: &Obstacles) -> bool {
    let before = *v;
    let was_in = cars.blocks_car(&before);
    v.step(d, dt);
    let knocked = !was_in && cars.blocks_car(v);
    let a_car = knocked && cars.meets_a_car(v);
    if knocked {
        *v = Vehicle { speed: before.speed * -0.2, wheel: v.wheel, ..before };
    }
    a_car
}

/// How near a stopped car someone hailing is offered as a fare from, m (the server takes them within
/// 12); how near one is for the pilot to be told to pull up by them; and how near the fare's lift
/// they're set down (it allows 60).
pub const HAIL: f32 = 9.0;
pub const PULL_UP: f32 = 45.0;
pub const SET_DOWN: f32 = 45.0;

/// Those hailing a ride by the lift nearest `at` and the ones either side of it, but for those `gone`
/// (down, or riding with somebody), the nearest first, each with how far off they are, m.
pub fn hailing(at: DeckPos, gone: &[u32]) -> Vec<(street::Rider, f32)> {
    let far = |x: f32, t: f32| (x - at.x).hypot(deck::round_from(RING, at.s, town::deck_s(t)));
    let near = (0..town::LIFTS)
        .min_by(|a, b| far(0.0, town::lift_t(*a)).total_cmp(&far(0.0, town::lift_t(*b))))
        .unwrap_or(0);
    let mut out = Vec::new();
    for k in [near + town::LIFTS - 1, near, near + 1] {
        street::each_rider(k % town::LIFTS, &mut |r| {
            if !gone.contains(&r.id) {
                out.push((*r, far(r.x, r.t)));
            }
        });
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}

/// Who a car stopped at `v` could take, of those [`hailing`]. The one `offered` last stays at hand a
/// little further out, so a car settling on its brakes at the edge of it doesn't lose them.
pub fn fare_at_hand(
    v: &Vehicle,
    hailing: &[(street::Rider, f32)],
    offered: Option<u32>,
) -> Option<street::Rider> {
    let reach = |r: &street::Rider| if offered == Some(r.id) { HAIL + 2.0 } else { HAIL };
    hailing.first().filter(|(r, d)| v.speed.abs() <= 1.5 && *d <= reach(r)).map(|(r, _)| *r)
}

/// What somebody of the town's crowd is called, given name and family's.
pub fn person_name(id: u32) -> String {
    use bc_sim::content::town::{FAMILY_NAMES, GIVEN_NAMES};
    let who = bc_sim::colony::census::identity(id);
    format!("{} {}", GIVEN_NAMES[usize::from(who.given)], FAMILY_NAMES[usize::from(who.family)])
}

/// Something in the town to go to, marked in the view: where it is on the ring's floor and how far
/// up its mark hangs, m, and what it's called.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub x: f32,
    pub s: f32,
    pub h: f32,
    pub name: String,
}

/// The cab to take from `at`: the front one (nothing before it to pull out round) of the nearest rank
/// with one, but those `taken` ([`parked_id`]).
pub fn front_cab(at: DeckPos, taken: &[(i32, i32)]) -> Option<Vehicle> {
    let mut best: Option<(f32, Vehicle)> = None;
    for aft in [false, true] {
        for lift in 0..u32::from(town::LIFTS) {
            // (Each rank from its front: the last of its cabs is the furthest on.)
            let front = (0..street::CABS).rev().filter_map(|j| street::cab(aft, lift * street::CABS + j));
            let mut there = front.map(|p| Vehicle::new(town::deck_s(p.t), p.x, p.yaw));
            let Some(v) = there.find(|v| !taken.contains(&parked_id(v))) else { continue };
            let d = (v.x - at.x).hypot(deck::round_from(RING, at.s, v.s));
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, v));
            }
        }
    }
    best.map(|(_, v)| v)
}

/// [`front_cab`], marked.
pub fn cab_mark(at: DeckPos, taken: &[(i32, i32)]) -> Option<Mark> {
    front_cab(at, taken).map(|v| Mark { x: v.x, s: v.s, h: 2.3, name: "CAB".into() })
}

/// Somebody hailing, by what they'd pay.
pub fn rider_mark(r: &street::Rider) -> Mark {
    let pay = bc_econ::wire::fare_for(r.id).map_or(String::new(), |(_, pay)| format!(" · {pay} CR"));
    Mark { x: r.x, s: town::deck_s(r.t), h: 2.5, name: format!("FARE{pay}") }
}

/// Lift `k`'s door, or the nearest lift's.
pub fn lift_mark(at: DeckPos, k: Option<u16>) -> Mark {
    let far = |k: u16| {
        let (x, t) = town::out_of_the_lift(k);
        (x - at.x).hypot(deck::round_from(RING, at.s, town::deck_s(t)))
    };
    let k =
        k.unwrap_or_else(|| (0..town::LIFTS).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or_default());
    let (x, t) = town::out_of_the_lift(k);
    Mark { x, s: town::deck_s(t), h: 3.5, name: town::lift_name(k).to_uppercase() }
}

/// Past this far round the ring a [`Mark`] is shown on the way there instead, over the road, m: the floor
/// rises between, and its own place would be up through the ceiling.
const MARK_FAR: f32 = 260.0;

/// Where to draw `m`'s mark for a view upright at `view_s`, and how far it is from `at`, m.
pub fn mark_seen(m: &Mark, at: DeckPos, view_s: f32) -> (Vec3, f32) {
    let ds = deck::round_from(RING, at.s, m.s);
    let far = (m.x - at.x).hypot(ds);
    let (x, s, h) =
        if ds.abs() > MARK_FAR { (0.0, at.s + MARK_FAR.copysign(ds), 6.0) } else { (m.x, m.s, m.h) };
    (crate::town_mesh::seen_from(view_s, x, s, h).0, far)
}

/// Whether a car stopped at `v` is in lift `to`'s square, near enough its door to set a fare down.
pub fn fare_is_there(v: &Vehicle, to: u16) -> bool {
    v.speed.abs() <= 1.5 && way_to_lift(DeckPos::new(RING, v.x, v.s, 0.0), 0.0, Some(to)).0 <= SET_DOWN
}

/// A car the town's people step aside from: a pilot's, where its middle is on the ring's floor,
/// its heading and how fast it goes (back: negative).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    pub x: f32,
    pub s: f32,
    pub yaw: f32,
    pub speed: f32,
}

impl Mover {
    pub fn of(v: &Vehicle) -> Self {
        Self { x: v.x, s: v.s, yaw: v.yaw, speed: v.speed }
    }
}

/// People mind a car coming at them from this far off, m, within this far either side of its way;
/// they start to step aside after [`REACT`] s, at [`SIDESTEP`] m/s, [`ASIDE`] m at most; and step
/// back over this far behind it.
const MIND: f32 = 6.0;
const MIND_SIDE: f32 = 2.6;
const REACT: f32 = 0.25;
const SIDESTEP: f32 = 3.0;
const ASIDE: f32 = 1.4;
const BEHIND: f32 = 4.0;
const PASSED: f32 = 2.6;
/// A car going this fast knocks down whoever it reaches, m/s; slower, it only shoves past.
pub const HIT_SPEED: f32 = 6.0;

/// How far someone at `(x, s)` has stepped aside from `car`: out of its way, by how long it's been
/// coming at them (so a slow car parts the crowd and a fast one doesn't give them time), and back
/// once it's past. A closed form of where each is: the same on every screen that sees the car.
/// `seed` says which way someone dead ahead goes.
pub fn dodge(x: f32, s: f32, seed: u32, car: &Mover) -> (f32, f32) {
    let speed = car.speed.abs();
    if speed < 1.0 {
        return (0.0, 0.0);
    }
    let (fx, fs) = bc_sim::car::forward(car.yaw);
    let (fx, fs) = if car.speed < 0.0 { (-fx, -fs) } else { (fx, fs) };
    let (rx, rs) = (x - car.x, deck::round_from(RING, car.s, s));
    let ahead = rx * fx + rs * fs;
    let side = rs * fx - rx * fs;
    // (Past them once its tail is: half a car's length and a bit.)
    let past = (-ahead - PASSED).max(0.0);
    if past >= BEHIND || ahead > MIND || side.abs() >= MIND_SIDE {
        return (0.0, 0.0);
    }
    // How long it's been coming at them, and how far that's let them get; easing back behind it.
    let since = (MIND - ahead.max(0.0)) / speed;
    let back = 1.0 - past / BEHIND;
    let reach = ((since - REACT) * SIDESTEP).clamp(0.0, ASIDE) * back * (1.0 - side.abs() / MIND_SIDE);
    let way = if side.abs() > 0.05 {
        side.signum()
    } else if seed & 1 == 0 {
        1.0
    } else {
        -1.0
    };
    (-fs * way * reach, fx * way * reach)
}

/// Whoever of the town's people a car at `v` runs down at tick `tick` plus `frac`: someone it
/// reaches, going [`HIT_SPEED`] or more, wherever they'd stepped aside to (or, out of the crowd,
/// wherever `loose` has them). Not those `down` already.
pub fn struck(
    v: &Vehicle,
    (tick, frac): (u32, f32),
    down: &[u32],
    loose: &crate::crowd::Loose,
) -> Option<bc_sim::colony::street::Person> {
    if v.speed.abs() < HIT_SPEED {
        return None;
    }
    let me = Mover::of(v);
    let t = town::town_t(v.s);
    let reach = CAR_CIRCLE.0 + bc_sim::foot::HALF;
    let circles = Obstacles::circles(v.x, v.s, v.yaw);
    let out = loose.within(v.x, v.s, 7.0).find(|l| {
        !down.contains(&l.id)
            && circles.iter().any(|(cx, cs)| (cx - l.x).hypot(deck::round_from(RING, *cs, l.s)) < reach)
    });
    if let Some(l) = out {
        return Some(l.person(v.s, t));
    }
    let mut hit = None;
    bc_sim::colony::street::each_person(v.x - 7.0, v.x + 7.0, t - 7.0, t + 7.0, tick, frac, &mut |p| {
        if hit.is_some() || down.contains(&p.id) || loose.has(p.id) {
            return;
        }
        let s = v.s + (p.t - t);
        let (dx, ds) = dodge(p.x, s, p.seed, &me);
        let (px, ps) = (p.x + dx, s + ds);
        if circles.iter().any(|(cx, cs)| (cx - px).hypot(cs - ps) < reach) {
            hit = Some(*p);
        }
    });
    hit
}

/// Which of the other pilots on foot in the town (`people`, by the plaza's ids, drawn where this
/// screen has them) a car at `v` runs down: one it reaches going [`HIT_SPEED`] or more, as it reaches
/// the town's people ([`struck`]). Not those down already, nor the store's traders. The server
/// judges it from its own poses (`Request::RunDown`).
pub fn struck_pilot(v: &Vehicle, people: &[(u16, bc_proto::presence::PersonPose)]) -> Option<u16> {
    if v.speed.abs() < HIT_SPEED {
        return None;
    }
    let reach = CAR_CIRCLE.0 + bc_sim::foot::HALF;
    let circles = Obstacles::circles(v.x, v.s, v.yaw);
    people
        .iter()
        .filter(|(_, p)| p.floor == bc_proto::presence::RING_DECK && !p.driving() && !p.down())
        .find(|(_, p)| {
            circles.iter().any(|(cx, cs)| (cx - p.x).hypot(deck::round_from(RING, *cs, p.s)) < reach)
        })
        .map(|(id, _)| *id)
}

/// Where a guide walks a pilot in the town to from `from` (their feet), by name (the dev hooks'
/// `walk_to`): `lift`, the step at the nearest lift's door; `boulevard`, the boulevard's pavement
/// between the lift's piers; `car`, beside the nearest parked car. The square and its avenue are open
/// ground, so these go straight. The route, and the way to face at its end.
pub fn route(spot: &str, from: Vec3) -> Option<(Vec<Vec3>, Vec3)> {
    let at = DeckPos::from_walker(RING, from);
    let near = |x: f32, t: f32| {
        let s = at.s + deck::round_from(RING, at.s, town::deck_s(t));
        DeckPos::new(RING, x, s, 0.0).walker()
    };
    match spot {
        "lift" => {
            let k = (0..town::LIFTS).min_by(|a, b| {
                let far =
                    |k: u16| deck::round_from(RING, at.s, town::deck_s(town::out_of_the_lift(k).1)).abs();
                far(*a).total_cmp(&far(*b))
            })?;
            let (x, t) = town::out_of_the_lift(k);
            // (From along the boulevard's kerb, out onto the square first: round the lift's pier.)
            let here = town::town_t(at.s);
            let beside = at.x > x && deck::round_from(RING, town::deck_s(t), at.s).abs() > town::LIFT_HALF_T;
            let mut way = if beside { vec![near(x - 3.0, here)] } else { Vec::new() };
            way.push(near(x, t));
            Some((way, Vec3::X))
        }
        "boulevard" => Some((vec![near(-town::BOULEVARD_HALF - 4.0, town::lift_t(0))], Vec3::X)),
        "car" => {
            let mut best: Option<(f32, Vehicle)> = None;
            each_parked(at.x, at.s, 400.0, |v| {
                let d = (v.x - at.x).hypot(v.s - at.s);
                if best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, v));
                }
            });
            let (_, mut v) = best?;
            // (In a cab rank, its front one.)
            if kerb_of(&v).is_some_and(street::is_cab) {
                v = front_cab(at, &[])?;
                v.s = at.s + deck::round_from(RING, at.s, v.s);
            }
            // Beside its kerb side: the pavement is towards the block, away from the street's middle.
            let (fx, fs) = v.forward();
            let side = 0.5 * v.spec().width + 1.2;
            let spot = DeckPos::new(RING, v.x + fs * side, v.s - fx * side, 0.0).walker();
            let (cx, cz) = (v.x - spot.x, -v.s - spot.z);
            // (To a cab's rank round the lift's pier: from the square, along its edge between its hedges
            // and the pier; from the boulevard's kerb, along that.)
            let mut way = Vec::new();
            if kerb_of(&v).is_some_and(street::is_cab) {
                let here = town::town_t(at.s);
                if at.x.abs() > town::LIFT_HALF_X {
                    let edge = (town::LIFT_HALF_X + 3.0).copysign(at.x);
                    way.extend([near(edge, here), near(edge, town::town_t(v.s))]);
                } else {
                    way.push(near(spot.x, here));
                }
            }
            way.push(spot);
            Some((way, Vec3::new(cx, 0.0, cz).normalize_or_zero()))
        }
        _ => None,
    }
}

/// How far off the town's traffic is heard over its bed, and its people over theirs, m.
pub const TRAFFIC_HEARD: f32 = 120.0;
pub const CROWD_HEARD: f32 = 30.0;

/// How much of the town's traffic a pilot at `at` hears, 0..1 (the street's bed,
/// `bc_sound::street`): each car of `traffic` within [`TRAFFIC_HEARD`] m, the nearer and the
/// faster the more (a jam idles), the sum easing towards 1 as the roads fill.
pub fn traffic_near(at: DeckPos, traffic: &[crate::traffic::Shown]) -> f32 {
    let sum: f32 = traffic
        .iter()
        .map(|c| {
            let d = (c.car.x - at.x).hypot(deck::round_from(RING, at.s, c.s));
            if d > TRAFFIC_HEARD {
                return 0.0;
            }
            let fade = 1.0 - d / TRAFFIC_HEARD;
            (c.car.speed / 15.0).clamp(0.0, 1.0) * fade / (1.0 + d / 12.0)
        })
        .sum();
    sum / (sum + 1.2)
}

/// How many of the town's people a pilot at `at` hears at `tick` plus `frac`, 0..1 (the crowd's
/// bed): the closed form's within [`CROWD_HEARD`] m (those standing about talk; those walking
/// past, less), the nearer the more, and `others` more (other pilots near, weighed alike), the sum
/// easing towards 1 as a square fills.
pub fn crowd_near(at: DeckPos, (tick, frac): (u32, f32), others: f32) -> f32 {
    let r = CROWD_HEARD;
    let mut sum = others.max(0.0);
    let t = town::town_t(at.s);
    bc_sim::colony::street::each_person(at.x - r, at.x + r, t - r, t + r, tick, frac, &mut |p| {
        let d = (p.x - at.x).hypot(p.t - t);
        let talks = if p.pose == bc_sim::colony::street::Pose::Stand { 1.0 } else { 0.6 };
        sum += talks * crowd_weight(d);
    });
    sum / (sum + 3.0)
}

/// How much another person `d` m off adds to [`crowd_near`]'s `others`.
pub fn crowd_weight(d: f32) -> f32 {
    if d > CROWD_HEARD { 0.0 } else { (1.0 - d / CROWD_HEARD) / (1.0 + d / 6.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walker::{Guide, Stride};
    use bc_sim::car::Drive;

    fn walk(w: &mut Walker, guide: &mut Guide, secs: f32) -> bool {
        for _ in 0..(secs * 60.0) as u32 {
            let stride = guide.steer(w, 1.0 / 60.0);
            w.step(&GROUND, &stride, 1.0 / 60.0);
            if guide.arrived() {
                return true;
            }
        }
        false
    }

    #[test]
    fn lamps_and_trees_stand_in_the_way() {
        // A park district's cell and a plain one: every post on a pavement, a walk or a park's grass.
        let mut posts = Vec::new();
        for cell in [3, 40, 75, 143] {
            crate::town_mesh::each_post(cell, &mut |x, t, r| posts.push((x, t, r)));
        }
        assert!(posts.len() > 40, "{} posts", posts.len());
        for &(x, t, _) in &posts {
            let on = town::ground_at(x, t);
            assert!(
                matches!(on, town::Ground::Pavement | town::Ground::RimWalk | town::Ground::Block(_)),
                "a post on {on:?} at ({x}, {t})"
            );
        }
        // Walked into and driven into; a step to the side, neither.
        let (x, t, _) = posts[0];
        let s = town::deck_s(t);
        let mut o = Obstacles::default();
        o.gather(DeckPos::new(RING, x + 3.0, s + 2.0, 0.0), 30.0, &[], &[], &[]);
        let body = |x: f32| (Vec3::new(x - 0.2, 0.0, -s - 0.2), Vec3::new(x + 0.2, 1.8, -s + 0.2));
        let ((a0, a1), (b0, b1)) = (body(x), body(x + 1.0));
        assert!(o.hits(a0, a1) && !o.hits(b0, b1));
        assert!(o.blocks_car(&Vehicle::new(s, x + 0.5, 0.0)));
        assert!(!o.blocks_car(&Vehicle::new(s, x + 2.5, 0.0)));
        // And across the seam, where the ring's `s` starts again.
        let seam = DeckPos::new(RING, 33.0, 4.0, 0.0);
        let mut both = Obstacles::default();
        both.gather(seam, 60.0, &[], &[], &[]);
        assert!(
            both.posts.iter().any(|p| p.1 < seam.s - 10.0) && both.posts.iter().any(|p| p.1 > seam.s + 10.0)
        );
    }

    #[test]
    fn the_radar_has_the_blocks_round_a_pilot_the_lift_they_stepped_out_of_and_whos_after_them() {
        let (x, t) = town::out_of_the_lift(0);
        let at = DeckPos::new(RING, x, town::deck_s(t), 0.0);
        let r = radar(at, 0.4, &[], None, &[]);
        // Home is the lift at their back; its square and the site across the line are both in it.
        assert_eq!((r.goal, r.fare), ([0.0, 0.0], false));
        assert!(r.lifts.contains(&[0.0, 0.0]) && r.lifts.len() == 1, "{:?}", r.lifts);
        let kinds: Vec<u32> = r.blocks.iter().map(|b| b[4] as u32).collect();
        assert!(kinds.contains(&2) && kinds.contains(&3) && kinds.contains(&0), "{kinds:?}");
        assert!(r.blocks.len() < 60, "{} blocks", r.blocks.len());
        // The square's at their feet, either side of the seam; nothing's further off than it sees.
        let by = |b: &&[f32; 5]| b[0] <= 30.0 && b[1] >= -30.0 && b[2] <= 30.0 && b[3] >= -30.0;
        let at_hand: Vec<&[f32; 5]> = r.blocks.iter().filter(by).collect();
        assert!(at_hand.iter().any(|b| b[4] == 2.0), "{at_hand:?}");
        assert!(r.blocks.iter().all(|b| b[2] <= RADAR && b[3] >= -RADAR && b[0] <= RADAR && b[1] >= -RADAR));
        // A fare for the next gate is a long way round; a car of the Watch's 30 m off is on it.
        let after = Vehicle::new(at.s + 30.0, at.x - 4.0, 0.0);
        let r = radar(at, 0.4, &[after], Some(1), &[]);
        assert!(r.fare && r.goal[1].abs() > 2_000.0, "{:?}", r.goal);
        assert_eq!(r.watch, vec![[-4.0, 30.0]]);
        // Free to take a fare: those hailing are on it, and it leads to the nearest.
        let hailing: Vec<street::Rider> = hailing(at, &[]).into_iter().map(|(r, _)| r).collect();
        let r = radar(at, 0.4, &[], None, &hailing);
        assert!(r.fare && r.hailing.len() == 8, "Hub Gate's, and no other lift's: {:?}", r.hailing);
        assert!(r.hailing.contains(&r.goal) && r.goal[0].hypot(r.goal[1]) < 50.0, "{:?}", r.goal);
        // By the canal, its water's on it.
        let quay = DeckPos::new(RING, town::CANAL.0 - 3.0, at.s + 300.0, 0.0);
        assert!(radar(quay, 0.0, &[], None, &[]).blocks.iter().any(|b| b[4] == 4.0));
    }

    #[test]
    fn a_district_is_named_once_a_pilot_is_well_into_it() {
        // Hub Gate's lift stands on the line between the last district and the first.
        let line = town::deck_s(0.0);
        let (first, last) = (district_at(line + 1.0).0, district_at(line - 1.0).0);
        assert_ne!(first, last);
        assert_eq!(district_from(line + 1.0, None).0, first);
        // A step over the line and back says nothing new; well over it, the next one's.
        assert_eq!(district_from(line - 1.0, Some(first)).0, first);
        assert_eq!(district_from(line - WELL_IN + 0.5, Some(first)).0, first);
        assert_eq!(district_from(line - WELL_IN - 0.5, Some(first)).0, last);
        assert_eq!(district_from(line + 5.0, Some(last)).0, last);
        assert_eq!(district_from(line + WELL_IN + 0.5, Some(last)).0, first);
    }

    #[test]
    fn woken_in_the_town_a_pilot_stands_where_the_server_says() {
        let (x, t) = (-60.0, 40.0);
        let (px, pt) = town::wake_spot(x, t);
        let w = bc_econ::wire::Wake { x: px, s: pt };
        let walker = woken(&w);
        let at = feet(&walker);
        assert!(
            (at.x - x).abs() < 0.05 && deck::round_from(RING, town::deck_s(t), at.s).abs() < 0.2,
            "{at:?}"
        );
        let (lo, hi) = (walker.feet - Vec3::new(0.3, -0.1, 0.3), walker.feet + Vec3::new(0.3, 1.8, 0.3));
        assert!(walker.grounded && !deck::solid(RING, lo, hi));
    }

    #[test]
    fn out_of_every_lift_a_pilot_stands_on_its_square_and_can_turn_and_ride_back_up() {
        for k in 0..town::LIFTS {
            let mut w = out_of_the_lift(k);
            let start = w.feet;
            for _ in 0..60 {
                w.step(&GROUND, &Stride::default(), 1.0 / 60.0);
            }
            assert!(w.grounded && (w.feet - start).length() < 0.02, "lift {k}: {:?}", w.feet);
            assert_eq!(lift_in_view(&w), None, "lift {k}: facing away from its door");
            w.turn(std::f32::consts::PI, 0.0);
            assert_eq!(lift_in_view(&w), Some(k), "lift {k}: turned to its door");
            let p = pose_of(&w);
            let (x, t) = town::out_of_the_lift(k);
            assert_eq!(p.floor, RING_DECK);
            assert!(
                (p.x - x).abs() < 1e-3 && (p.s - town::deck_s(t)).abs() < 0.01 && p.h.abs() < 0.02,
                "{p:?}"
            );
        }
        assert_eq!(district_at(town::deck_s(10.0)).1, "CHARTER SQUARE");
        // The way home: from 100 m fore of Hub Gate's door, looking at it (+x), it's dead ahead;
        // looking the way `s` grows (−z), +x is on the right hand.
        let (x, t) = town::out_of_the_lift(0);
        let from = DeckPos::new(RING, x - 100.0, town::deck_s(t), 0.0);
        let facing = |dir: Vec3| Walker::at(from.walker(), dir).yaw;
        let (far, arrow) = way_to_a_lift(from, facing(Vec3::X));
        assert!((far - 100.0).abs() < 0.1 && arrow == '↑', "{far} {arrow}");
        assert_eq!(way_to_a_lift(from, facing(-Vec3::X)).1, '↓');
        assert_eq!(way_to_a_lift(from, facing(-Vec3::Z)).1, '→');
        assert_eq!(way_to_a_lift(from, facing(Vec3::Z)).1, '←');
        assert_eq!(district_at(town::deck_s(-10.0)).1, "THE BUILDING SITE");
    }

    #[test]
    fn a_pilot_walks_from_the_lift_to_the_boulevard_and_back_and_on_round_the_seam() {
        let mut w = out_of_the_lift(0);
        let (there, facing) = route("boulevard", w.feet).unwrap();
        let mut guide = Guide::new(there, Some(facing));
        assert!(walk(&mut w, &mut guide, 40.0), "to the boulevard: stuck at {:?}", w.feet);
        let (back, facing) = route("lift", w.feet).unwrap();
        let mut guide = Guide::new(back, Some(facing));
        assert!(walk(&mut w, &mut guide, 40.0), "back to the lift: stuck at {:?}", w.feet);
        for _ in 0..60 {
            let stride = guide.steer(&mut w, 1.0 / 60.0);
            w.step(&GROUND, &stride, 1.0 / 60.0);
        }
        assert_eq!(lift_in_view(&w), Some(0), "at {:?} looking {:?}", w.feet, w.look());
        // Along the boulevard's pavement across where the deck's `s` wraps: on they go, kept in its
        // round, the plaza's pose with them.
        let mut w = Walker::at(DeckPos::new(RING, -35.0, round() - 4.0, 0.0).walker(), -Vec3::Z);
        w.grounded = true;
        let mut wrapped = false;
        for _ in 0..(3.0 * 60.0) as u32 {
            w.step(&GROUND, &Stride { forward: 1.0, ..Stride::default() }, 1.0 / 60.0);
            wrapped |= keep_round(&mut w);
        }
        let p = pose_of(&w);
        assert!(wrapped && p.s > 4.0 && p.s < 20.0, "{p:?}");
    }

    /// E takes what the pilot looks at, not what stands nearest (Kotaku on GTA 6: looting a body
    /// got Jason into the car beside it); with nothing looked at, the nearest.
    #[test]
    fn e_takes_what_is_looked_at_over_what_is_nearest() {
        let at = DeckPos::new(RING, 20.0, 500.0, 0.0);
        // Looking along −x: (x − 3) is dead ahead, (s + 3) off to the side (−s is +z).
        let look = Vec3::new(-1.0, 0.0, 0.0);
        assert!((facing(at, look, 17.0, 500.0) - 1.0).abs() < 1e-5);
        assert!(facing(at, look, 20.0, 503.0).abs() < 1e-5);
        assert!(facing(at, look, 23.0, 500.0) < -0.99);
        // Ahead but further beats beside and nearer; beside and behind, the nearer.
        assert_eq!(pick([("beside", 0.5, 0.0), ("ahead", 2.0, 0.95)]), Some("ahead"));
        assert_eq!(pick([("ahead", 2.0, 0.7), ("squarer", 2.4, 0.9)]), Some("squarer"));
        assert_eq!(pick([("beside", 1.5, 0.1), ("behind", 0.4, -0.9)]), Some("behind"));
        assert_eq!(pick::<&str>([]), None);
        // Round the ring's seam too.
        let near_seam = DeckPos::new(RING, 20.0, round() - 1.0, 0.0);
        assert!(facing(near_seam, Vec3::new(0.0, 0.0, -1.0), 20.0, 1.0) > 0.99);
    }

    #[test]
    fn cars_stand_parked_along_the_streets_the_same_for_everyone_and_one_can_be_driven_off() {
        let (x, t) = town::out_of_the_lift(0);
        let s = town::deck_s(t);
        let mut cars = Vec::new();
        each_parked(x, s, 300.0, |v| cars.push(v));
        assert!(cars.len() > 20, "{} cars within 300 m of Hub Gate's lift", cars.len());
        // Asked again from a little way off (the other side of where the town's `t` wraps), the same
        // cars.
        let mut again = Vec::new();
        each_parked(x + 40.0, s + 25.0, 400.0, |v| again.push(v));
        for v in &cars {
            let same = |a: &Vehicle| {
                (a.x - v.x).abs() < 1e-3 && deck::round_from(RING, a.s, v.s).abs() < 0.02 && a.yaw == v.yaw
            };
            assert!(again.iter().any(same), "{v:?}");
        }
        // Each stands clear on a street's carriageway, by its kerb; no two share a bay.
        for (i, v) in cars.iter().enumerate() {
            assert!(v.fits(v.s, v.x, v.yaw), "{v:?} is in a wall");
            assert_eq!(town::ground_at(v.x, town::town_t(v.s)), town::Ground::Road, "{v:?}");
            // Its bay, as the server names it, has it in it.
            let kerb = kerb_of(v).expect("in a bay");
            let p = bc_sim::colony::street::parked(kerb).expect("a car in its bay");
            assert!((p.x - v.x).abs() < 1e-3 && deck::round_from(RING, town::deck_s(p.t), v.s).abs() < 0.02);
            // And told the kerb (the server's taken set), a client finds the same car.
            let told = parked_car(kerb).expect("the same car");
            assert_eq!((parked_id(&told), told.yaw), (parked_id(v), v.yaw));
            for o in &cars[i + 1..] {
                assert!((o.x - v.x).hypot(o.s - v.s) > 4.5, "{v:?} and {o:?}");
                assert_ne!(parked_id(v), parked_id(o));
                assert_ne!(kerb_of(o), Some(kerb));
            }
        }
        // A pilot walked to the nearest stands at its side and can take it; driven off, it goes.
        let mut w = out_of_the_lift(0);
        let (there, facing) = route("car", w.feet).unwrap();
        let mut guide = Guide::new(there, Some(facing));
        assert!(walk(&mut w, &mut guide, 120.0), "to a car: stuck at {:?}", w.feet);
        let (mut car, left) = car_at_hand(feet(&w), &[], &[]).expect("a car at hand");
        assert_eq!(left, None);
        // Taken, its bay is empty; left where the pilot got out, it's at hand there.
        assert!(
            car_at_hand(feet(&w), &[parked_id(&car)], &[])
                .is_none_or(|(v, _)| parked_id(&v) != parked_id(&car))
        );
        assert_eq!(car_at_hand(feet(&w), &[parked_id(&car)], &[car]).map(|(_, k)| k), Some(Some(0)));
        let from = (car.x, car.s);
        for _ in 0..(4.0 * 60.0) as u32 {
            car.step(&Drive { throttle: 1.0, ..Drive::default() }, 1.0 / 60.0);
        }
        assert!((car.s - from.1).abs() > 20.0 && (car.x - from.0).abs() < 0.5, "{car:?}");
        let p = pose_driving(&car);
        assert!(p.driving() && p.floor == RING_DECK && (0.0..round()).contains(&p.s));
    }

    #[test]
    fn the_cars_standing_about_stop_a_walker_and_a_car_and_the_traffic_stops_a_car() {
        let (x, t) = town::out_of_the_lift(0);
        let at = DeckPos::new(RING, x, town::deck_s(t), 0.0);
        let mut near = Vec::new();
        each_parked(at.x, at.s, 300.0, |v| near.push(v));
        let target = near[0];
        let here = DeckPos::new(RING, target.x, target.s, 0.0);
        let mut cars = Obstacles::default();
        cars.gather(here, 40.0, &[], &[], &[]);
        assert!(!cars.is_empty());
        // A walker walked at its side from the pavement stops short of it; with it taken, walks on.
        let (fx, fs) = target.forward();
        let start = DeckPos::new(RING, target.x + fs * 4.0, target.s - fx * 4.0, 0.0);
        let walk = |cars: &Obstacles| {
            let to_car = Vec3::new(target.x - start.x, 0.0, -(target.s - start.s)).normalize();
            let mut w = Walker::at(start.walker(), to_car);
            w.grounded = true;
            for _ in 0..(4.0 * 60.0) as u32 {
                w.step(&Street(cars), &Stride { forward: 1.0, ..Stride::default() }, 1.0 / 60.0);
            }
            (feet(&w).x - target.x).hypot(feet(&w).s - target.s)
        };
        let stopped = walk(&cars);
        assert!((1.0..1.6).contains(&stopped), "stopped {stopped} m from its middle");
        let mut gone = Obstacles::default();
        gone.gather(here, 40.0, &[parked_id(&target)], &[], &[]);
        assert!(walk(&gone) > 3.0, "through where it stood");
        // A car left out on Hub Gate's square (nothing else about): one driven at it from behind
        // knocks against it and stops; never inside it.
        let left = Vehicle::new(town::deck_s(60.0), -100.0, std::f32::consts::FRAC_PI_2);
        let by = DeckPos::new(RING, left.x, left.s, 0.0);
        let mut square = Obstacles::default();
        square.gather(by, 25.0, &[], &[left], &[]);
        assert_eq!(square.len(), 1);
        let mut v = Vehicle::new(left.s, left.x - 22.0, left.yaw);
        let mut knocked = false;
        for _ in 0..(8.0 * 60.0) as u32 {
            let before = v.speed;
            drive(&mut v, &Drive { throttle: 1.0, ..Drive::default() }, 1.0 / 60.0, &square);
            knocked |= before > 2.0 && v.speed < 0.0;
            assert!(!square.blocks_car(&v), "inside it: {v:?}");
        }
        assert!(knocked, "{v:?}");
        assert!(v.x < left.x - 3.0 && v.x > left.x - 8.0, "{v:?}");
        // The traffic's cars are there to knock against too: one on the boulevard, where the tick
        // has it.
        let mut on_the_boulevard = None;
        bc_sim::colony::street::each_car(0.0, 32.0, t, t + 300.0, 900, 0.0, &mut |c| {
            on_the_boulevard = on_the_boulevard.or(Some(*c));
        });
        let c = on_the_boulevard.expect("a car on the boulevard");
        let by = DeckPos::new(RING, c.x, at.s + (c.t - t), 0.0);
        let mut cars = Obstacles::default();
        let mut traffic = crate::traffic::Traffic::default();
        traffic.step(by, 30.0, (900, 0.0), bc_sim::DT, &[]);
        cars.gather(by, 30.0, &[], &[], traffic.cars());
        assert!(cars.blocks_car(&Vehicle::new(by.s + 1.0, by.x, c.yaw)));
        assert!(!cars.blocks_car(&Vehicle::new(by.s, by.x + 6.0, c.yaw)));
        let w = by.walker();
        assert!(!cars.hits(w - Vec3::new(0.3, 0.0, 0.3), w + Vec3::new(0.3, 1.8, 0.3)), "no wall on foot");
    }

    #[test]
    fn people_step_aside_from_a_slow_car_and_a_fast_one_runs_them_down() {
        use bc_sim::colony::street;
        // Somebody walking a block's pavement near Hub Gate, and a car driven straight at them from
        // 20 m back along the way they walk.
        let (x, t) = town::out_of_the_lift(0);
        let mut who = None;
        street::each_person(x - 200.0, x + 200.0, t + 30.0, t + 200.0, 0, 0.0, &mut |p| {
            if p.pose == street::Pose::Walk && p.speed > 0.5 {
                who = who.or(Some(*p));
            }
        });
        let p = who.expect("somebody walking");
        let s = town::deck_s(p.t);
        let (fx, fs) = bc_sim::car::forward(p.yaw);
        let run = |speed: f32| {
            // (A frozen moment: the person where tick 0 has them, the car closing at `speed`.)
            let mut least = f32::MAX;
            let mut hit = false;
            let mut d = 20.0;
            while d > -8.0 {
                let car = Vehicle { speed, ..Vehicle::new(s - fs * d, p.x - fx * d, p.yaw) };
                let (dx, ds) = dodge(p.x, s, p.seed, &Mover::of(&car));
                // How far off the car's line they are as its nose reaches them.
                if d.abs() < 2.0 {
                    least = least.min(dx.hypot(ds));
                }
                hit |= struck(&car, (0, 0.0), &[], &Default::default()).is_some_and(|h| h.id == p.id);
                d -= speed / 60.0;
            }
            (least, hit)
        };
        let (aside, hit) = run(3.0);
        assert!(aside > 1.2 && !hit, "a slow car: {aside} m aside, hit {hit}");
        let (aside, hit) = run(18.0);
        assert!(aside < 0.4 && hit, "a fast one: {aside} m aside, hit {hit}");
        // Already down, nobody's hit twice; and nobody minds a car standing still or one going away.
        let on_them = Vehicle { speed: 18.0, ..Vehicle::new(s, p.x, p.yaw) };
        assert!(struck(&on_them, (0, 0.0), &[], &Default::default()).is_some());
        assert!(struck(&on_them, (0, 0.0), &[p.id], &Default::default()).is_none_or(|h| h.id != p.id));
        let parked = Mover { speed: 0.0, ..Mover::of(&on_them) };
        assert_eq!(dodge(p.x + 0.5, s, 0, &parked), (0.0, 0.0));
        let gone = Mover { x: p.x + fx * 12.0, s: s + fs * 12.0, ..Mover::of(&on_them) };
        assert_eq!(dodge(p.x, s, 0, &gone), (0.0, 0.0));
    }

    #[test]
    fn a_fast_car_runs_another_pilot_down_and_a_slow_one_doesnt() {
        use bc_proto::presence::{PersonPose, RIDE_CAR, RIDE_DOWN, RING_DECK};
        let (x, t) = town::out_of_the_lift(0);
        let s = town::deck_s(t);
        let pilot =
            |dx: f32, ds: f32| PersonPose { floor: RING_DECK, x: x + dx, s: s + ds, ..PersonPose::default() };
        // A car facing +x (τ/4), its nose a metre short of them.
        let car = |speed: f32| Vehicle { speed, ..Vehicle::new(s, x, core::f32::consts::FRAC_PI_2) };
        let ahead = [(7, pilot(2.0, 0.0))];
        assert_eq!(struck_pilot(&car(HIT_SPEED + 4.0), &ahead), Some(7));
        assert_eq!(struck_pilot(&car(HIT_SPEED - 1.0), &ahead), None, "slow: only shoves past");
        assert_eq!(struck_pilot(&car(14.0), &[(7, pilot(0.0, 4.0))]), None, "beside its way");
        // Not somebody down already, or another driver.
        let down = PersonPose { ride: RIDE_DOWN, ..pilot(2.0, 0.0) };
        let driving = PersonPose { ride: RIDE_CAR, ..pilot(2.0, 0.0) };
        let none = [(7, down), (8, driving)];
        assert_eq!(struck_pilot(&car(14.0), &none), None);
    }

    #[test]
    fn a_fare_hails_from_the_kerb_and_is_set_down_at_another_lift() {
        let (x, t) = town::out_of_the_lift(0);
        let at = DeckPos::new(RING, x, town::deck_s(t), 0.0);
        let all = hailing(at, &[]);
        // Hub Gate's eight, then its neighbours' (three kilometres round either way).
        assert!(all.len() == 24 && all[7].1 < 120.0 && all[8].1 > 2_900.0, "{all:?}");
        let r = all[0].0;
        let car = |off: f32, speed: f32| Vehicle {
            speed,
            ..Vehicle::new(town::deck_s(r.t), r.x - r.x.signum() * off, 0.0)
        };
        let by = |v: &Vehicle, gone: &[u32]| {
            fare_at_hand(v, &hailing(DeckPos::new(RING, v.x, v.s, 0.0), gone), None).map(|r| r.id)
        };
        // In the kerb's lane, stopped; not driving past, not from the next lane, nor somebody gone.
        assert_eq!(by(&car(4.5, 0.0), &[]), Some(r.id));
        assert_eq!(by(&car(4.5, 8.0), &[]), None, "driving past");
        assert_eq!(by(&car(11.0, 0.0), &[]), None, "a lane out");
        assert_ne!(by(&car(4.5, 0.0), &[r.id]), Some(r.id), "gone already");
        // Once offered, not lost for settling a little back from the edge of it.
        let edge = car(HAIL + 1.0, 0.0);
        let near = hailing(DeckPos::new(RING, edge.x, edge.s, 0.0), &[]);
        assert!(
            fare_at_hand(&edge, &near, None).is_none() && fare_at_hand(&edge, &near, Some(r.id)).is_some()
        );
        assert!(person_name(r.id).contains(' '));
        // Set down by the lift they asked for: the next gate's, stopped, and only there.
        let (lx, lt) = town::out_of_the_lift(1);
        let at_tower_hill = Vehicle::new(town::deck_s(lt) + 20.0, lx - 20.0, 0.0);
        assert!(fare_is_there(&at_tower_hill, 1) && !fare_is_there(&at_tower_hill, 0));
        assert!(!fare_is_there(&Vehicle { speed: 9.0, ..at_tower_hill }, 1));
        let (far, _) = way_to_lift(DeckPos::new(RING, x, town::deck_s(t), 0.0), 0.0, Some(1));
        assert!((far - town::ROUND / 6.0).abs() < 1.0, "a gate to the next: {far} m");
        assert_eq!((town::lift_name(0), town::lift_name(1)), ("HUB GATE", "TOWER HILL"));
    }

    /// A new pilot wakes with it all ahead: clear of every wall, the rank and the people hailing past it
    /// in the view, and nothing of the lift's pier between.
    #[test]
    fn a_new_pilot_wakes_looking_up_the_boulevard_at_the_cabs() {
        let w = first_light();
        let at = feet(&w);
        assert!(town::stands_clear(at.x, town::town_t(at.s)), "{at:?}");
        let look = Vec3::new(w.yaw.sin(), 0.0, w.yaw.cos());
        // Whether anything stands `p` (across, on) from them at the height of their eye.
        let blocked = |p: Vec3| {
            let q = Vec3::new(at.x + p.x, 1.65, -at.s + p.z);
            deck::solid(RING, q - Vec3::splat(0.05), q + Vec3::splat(0.05))
        };
        // Nothing of the lift's pier or of a stall close by in the view, from edge to edge of a wide
        // window.
        for deg in -45..=45 {
            let way = glam::Quat::from_rotation_y((deg as f32).to_radians()) * look;
            for k in 1..20 {
                assert!(!blocked(way * k as f32), "a wall {k} m off, {deg} degrees round");
            }
        }
        let sees = |x: f32, s: f32, half: f32| {
            let to = Vec3::new(x - at.x, 0.0, -deck::round_from(RING, at.s, s));
            let clear = (1..60).all(|k| !blocked(to * (k as f32 / 60.0)));
            clear && look.dot(to.normalize()) > half.to_radians().cos()
        };
        for k in 1..street::CABS {
            let c = street::cab(false, k).unwrap();
            assert!(sees(c.x, town::deck_s(c.t), 40.0), "cab {k}");
        }
        // The First Argo, as far as its plinth.
        use bc_sim::colony::square;
        let plan = square::Plan::of(square::FIRST_ARGO).unwrap();
        let (x, t) = plan.at(square::COURT.0, square::COURT.1 - square::PLINTH.0 - 0.3);
        assert!(sees(x, town::deck_s(t), 36.0), "the First Argo");
        let ahead = |(r, _): &&(street::Rider, f32)| r.dir < 0.0 && r.t > 0.5 * town::ROUND;
        let riders = hailing(at, &[]);
        let seen =
            riders.iter().filter(ahead).filter(|(r, d)| *d < 90.0 && sees(r.x, town::deck_s(r.t), 26.0));
        assert_eq!(seen.count(), 2, "{riders:?}");
        // The nearest cab's mark, and one far round the ring drawn over the road on the way there.
        let cab = cab_mark(at, &[]).unwrap();
        assert!(mark_seen(&cab, at, at.s).1 < 40.0, "{cab:?}");
        let front = street::cab(false, street::CABS - 1).unwrap();
        assert!((cab.s - town::deck_s(front.t)).abs() < 0.1, "the front of the rank: {cab:?}");
        let (p, far) = mark_seen(&lift_mark(at, Some(1)), at, at.s);
        assert!(far > 3_000.0 && p.length() < 300.0 && p.y < 40.0, "{p:?} {far}");
    }

    /// The guide's ways to a cab and back to the lift go round the lift's pier.
    #[test]
    fn the_way_to_the_rank_and_back_is_clear() {
        let mut w = first_light();
        for spot in ["car", "lift", "car", "lift", "boulevard", "car", "lift"] {
            let (way, facing) = route(spot, w.feet).unwrap();
            let mut g = crate::walker::Guide::new(way, Some(facing));
            for _ in 0..30 * 60 {
                let stride = g.steer(&mut w, bc_sim::DT);
                w.step(&GROUND, &stride, bc_sim::DT);
            }
            assert!(g.arrived(), "{spot}: stuck at {:?}", feet(&w));
        }
    }

    #[test]
    fn the_street_is_heard_by_whats_near() {
        use crate::traffic::Shown;
        use bc_sim::colony::street::{Car, Kind as CarKind};
        let at = DeckPos::new(RING, -40.0, 500.0, 0.0);
        let car = |x: f32, s: f32, speed: f32| Shown {
            car: Car { id: 1, x, t: 0.0, yaw: 0.0, speed, kind: CarKind::Car, seed: 0 },
            s,
        };
        assert_eq!(traffic_near(at, &[]), 0.0);
        let one = traffic_near(at, &[car(-35.0, 505.0, 15.0)]);
        assert!(one > 0.2 && one < 0.6, "{one}");
        // Stopped, it idles; far off, it's not heard; across the ring's seam it is.
        assert_eq!(traffic_near(at, &[car(-35.0, 505.0, 0.0)]), 0.0);
        assert_eq!(traffic_near(at, &[car(-35.0, 500.0 + TRAFFIC_HEARD + 5.0, 15.0)]), 0.0);
        let seam = DeckPos::new(RING, -40.0, round() - 2.0, 0.0);
        assert!(traffic_near(seam, &[car(-35.0, 3.0, 15.0)]) > 0.2);
        // A busy road is louder, and never past 1.
        let busy: Vec<Shown> =
            (0..30).map(|k| car(-30.0 + (k % 6) as f32 * 3.0, 450.0 + k as f32 * 4.0, 17.0)).collect();
        let loud = traffic_near(at, &busy);
        assert!(loud > one && loud < 1.0, "{loud}");

        // The people: beside the blocks, and nobody in the boulevard's middle (its median is
        // farther from them than they're heard).
        let (mut beside, mut middle) = (0.0f32, 0.0f32);
        for k in 0..60 {
            let s = 200.0 + k as f32 * 40.0;
            beside = beside.max(crowd_near(DeckPos::new(RING, -40.0, s, 0.0), (1_000, 0.0), 0.0));
            middle = middle.max(crowd_near(DeckPos::new(RING, 0.0, s, 0.0), (1_000, 0.0), 0.0));
        }
        assert!(beside > 0.1 && middle < beside, "{beside} beside the blocks, {middle} in the middle");
        // Others near add to it; the level stays under 1.
        let here = DeckPos::new(RING, 0.0, 300.0, 0.0);
        let alone = crowd_near(here, (1_000, 0.0), 0.0);
        let with = crowd_near(here, (1_000, 0.0), 6.0 * crowd_weight(3.0));
        assert!(with > alone && with < 1.0);
        assert_eq!(crowd_weight(CROWD_HEARD + 1.0), 0.0);
    }
}
