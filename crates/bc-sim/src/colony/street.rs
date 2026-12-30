//! The town's street life (`docs/FREE_ROAM.md`, P1, the ambient tier): its traffic and its people on
//! foot as closed forms of the tick and of where you ask. Every client works out the same cars and the same people from the tick; nothing about them
//! is stored or sent, and nothing here allocates.
//!
//! **Traffic** runs round the ring and never across it: every lane ([`lane`]) is a loop the whole way
//! round, its cars in places a fixed way apart, all at the lane's own speed, so no car's path ever
//! crosses another's and none closes on the one ahead. The boulevard's carriageways run one way each
//! (three lanes of them, the fastest by the median); the rim roads and the streets between the
//! columns of blocks carry a lane each way, keeping right. A lap takes a whole number of ticks, so
//! where a car is depends only on the tick within its lane's lap.
//!
//! **People** walk round their own block ([`each_person`]): inside its kerb, clear of its buildings,
//! a lap of it a whole number of ticks; some stand about in the lifts' squares, and a few of those
//! wait at the boulevard's kerb with an arm up for a ride ([`rider`]); and strollers go round the ring
//! along the rim walks. Nobody steps into a road.
//!
//! **Cabs** stand in a rank at the kerb by every lift ([`cab`]), in the boulevard's kerb lane, which the
//! traffic leaves clear: the colony's own, anyone's to drive.
//!
//! Positions are the town's own: `x` across the ring, `t` round it from Hub Gate (given in the turn
//! of the ring they were asked in, so a span astride Hub Gate comes back whole). Headings are the
//! walker's yaw (0 faces −t; π the way `t` grows).

use core::f32::consts::{FRAC_PI_2, PI};

use super::square;
use super::town::{
    self, BOULEVARD_COLUMNS, BOULEVARD_HALF, BlockId, BlockUse, CELL, CELLS, CELLS_PER_DISTRICT, COLUMNS,
    LIFTS, MEDIAN_HALF, PAVEMENT, RIM_ROAD, RIM_WALK, ROUND, STREET,
};
use crate::TICK_HZ;
use crate::content::town::DistrictKind;
use crate::math::floor;
use crate::world::COLONY_HALF_WIDTH;

const HZ: f32 = TICK_HZ as f32;

/// What's driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Car,
    Van,
    Taxi,
    /// One of the Watch's cars, on its beat.
    Watch,
}

/// A lane of the town's traffic: a loop round the ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    /// Across the ring, m.
    pub x: f32,
    /// The way it runs: 1 the way `t` grows, −1 back.
    pub dir: f32,
    /// A lap of the ring, ticks.
    pub lap: u32,
    /// Its places for cars, round the ring.
    pub slots: u32,
    /// The share of its places with a car in them.
    pub fill: f32,
}

impl Lane {
    /// How fast its cars go, m/s.
    pub fn speed(&self) -> f32 {
        ROUND * HZ / self.lap as f32
    }

    /// How far apart its places are, m.
    pub fn pitch(&self) -> f32 {
        ROUND / self.slots as f32
    }
}

const fn lane_of(x: f32, dir: f32, speed: f32, pitch: f32, fill: f32) -> Lane {
    Lane { x, dir, lap: (ROUND * HZ / speed + 0.5) as u32, slots: (ROUND / pitch) as u32, fill }
}

/// The boulevard's lanes out from its median (its carriageways' middles are ±20; lanes 6 m wide), and
/// how fast each runs, m/s: the kerb's lane is left clear.
const BOULEVARD_LANES: [(f32, f32); 3] =
    [(MEDIAN_HALF + 3.0, 19.0), (MEDIAN_HALF + 9.0, 16.0), (MEDIAN_HALF + 15.0, 13.0)];
/// A two-way road's lane off its middle, m: the streets', and the rim roads'.
pub const STREET_LANE: f32 = 1.75;
pub const RIM_LANE: f32 = 1.875;
/// The streets between columns of blocks (a column's far edge where a street is what's there).
const STREETS: usize = 10;
/// How many lanes there are.
pub const LANES: usize = 2 * BOULEVARD_LANES.len() + 4 + 2 * STREETS;

/// The street along column `c`'s far edge, if a street is what's there: its middle, m across the ring.
fn street_x(c: u8) -> Option<f32> {
    let (_, x1, _, hi) = town::column(c);
    (hi == STREET * 0.5).then_some(x1)
}

/// Lane `k` of the town's traffic (0 to [`LANES`]): the boulevard's, the rim roads', the streets'.
/// Traffic keeps right: looking the way `t` grows, right is aft (+x).
pub fn lane(k: usize) -> Option<Lane> {
    let b = BOULEVARD_LANES.len();
    if k < 2 * b {
        // Aft of the median the way `t` grows; fore of it, back.
        let (off, speed) = BOULEVARD_LANES[k % b];
        let dir = if k < b { 1.0 } else { -1.0 };
        return Some(lane_of(dir * off, dir, speed, 34.0, 0.5));
    }
    let k = k - 2 * b;
    if k < 4 {
        // The rim roads: fore and aft, a lane each way.
        let mid = (COLONY_HALF_WIDTH - RIM_WALK - 0.5 * RIM_ROAD) * if k < 2 { -1.0 } else { 1.0 };
        let dir = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        return Some(lane_of(mid + dir * RIM_LANE, dir, 12.0, 30.0, 0.3));
    }
    let k = k - 4;
    let street = k / 2;
    let mut n = 0;
    let mut c = 0;
    while c < COLUMNS {
        if let Some(x) = street_x(c) {
            if n == street {
                let dir = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
                // Each street at its own pace, so they don't run in step.
                let speed = 8.5 + 0.45 * (street % 5) as f32;
                return Some(lane_of(x + dir * STREET_LANE, dir, speed, 22.0, 0.42));
            }
            n += 1;
        }
        c += 1;
    }
    None
}

/// A car of the town's traffic, where the tick has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    /// Its lane and its place in it: the same car all the way round.
    pub id: u32,
    pub x: f32,
    pub t: f32,
    pub yaw: f32,
    pub speed: f32,
    pub kind: Kind,
    pub seed: u32,
}

/// How far a lane's traffic has gone round at tick `tick` plus `frac`, m (the way it runs).
fn gone(l: &Lane, tick: u32, frac: f32) -> f32 {
    ((tick % l.lap) as f32 + frac.clamp(0.0, 1.0)) / l.lap as f32 * ROUND
}

/// Every car of the town's traffic within `x0..x1` across the ring and `t0..t1` round it (any `t`,
/// either side of Hub Gate) at tick `tick` plus `frac` of the next.
pub fn each_car(x0: f32, x1: f32, t0: f32, t1: f32, tick: u32, frac: f32, f: &mut impl FnMut(&Car)) {
    for k in 0..LANES {
        let Some(l) = lane(k) else { continue };
        if l.x < x0 || l.x > x1 {
            continue;
        }
        let pitch = l.pitch();
        let off = l.dir * gone(&l, tick, frac);
        // Place `i` is at `(i + ½) pitch + off`, whichever turn of the ring `i` counts in.
        let (i0, i1) = (floor((t0 - off) / pitch - 0.5) as i32 + 1, floor((t1 - off) / pitch - 0.5) as i32);
        for i in i0..=i1 {
            let slot = i.rem_euclid(l.slots as i32) as u32;
            let seed = town::mix(k as u32, slot, 0xCA7);
            if town::unit(seed, 1) >= l.fill {
                continue;
            }
            let kind = kind_of(seed);
            f(&Car {
                id: (k as u32) << 16 | slot,
                x: l.x,
                t: (i as f32 + 0.5) * pitch + off,
                yaw: if l.dir > 0.0 { PI } else { 0.0 },
                speed: l.speed(),
                kind,
                seed,
            });
        }
    }
}

/// What a car of the traffic with seed `seed` is.
fn kind_of(seed: u32) -> Kind {
    match seed % 23 {
        0 => Kind::Watch,
        1..=3 => Kind::Taxi,
        4..=7 => Kind::Van,
        _ => Kind::Car,
    }
}

/// How far behind its place in its lane a client lets a car of the traffic be held by what's in its
/// way, m (`bc_client_core::traffic`): past that it drives on. A car stopped for the taking is no
/// further behind its place than this.
pub const PATIENCE: f32 = 900.0;

/// The car of the traffic `id` names ([`Car::id`]: its lane and its place in it) where the tick has
/// it at `tick`, if that place has a car in it (`t` within the ring's round).
pub fn car(id: u32, tick: u32) -> Option<Car> {
    let (k, slot) = ((id >> 16) as usize, id & 0xFFFF);
    let l = lane(k)?;
    if slot >= l.slots {
        return None;
    }
    let seed = town::mix(k as u32, slot, 0xCA7);
    if town::unit(seed, 1) >= l.fill {
        return None;
    }
    let t = (slot as f32 + 0.5) * l.pitch() + l.dir * gone(&l, tick, 0.0);
    Some(Car {
        id,
        x: l.x,
        t: town::wrap(t),
        yaw: if l.dir > 0.0 { PI } else { 0.0 },
        speed: l.speed(),
        kind: kind_of(seed),
        seed,
    })
}

/// How somebody on foot holds themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Walk,
    Stand,
    /// At the kerb by a lift, an arm up for a ride ([`rider`]).
    Hail,
    /// On a bench of a lift's square (`square::about`).
    Sit,
}

/// One of the town's people on foot, where the tick has them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    /// Who they are: the same person every tick.
    pub id: u32,
    pub x: f32,
    pub t: f32,
    pub yaw: f32,
    pub speed: f32,
    /// Where they are in their stride, 0 to 1.
    pub stride: f32,
    pub pose: Pose,
    pub seed: u32,
}

/// How far in from its kerb a block's people walk, m (and the other way's file, [`FILE`] further in):
/// clear of its buildings, which stand 2 m in.
pub const WALK_IN: f32 = 0.8;
pub(super) const FILE: f32 = 0.6;
/// A stride's length, m.
const STRIDE: f32 = 1.45;
/// The most people a block has walking round it, and standing about in it.
pub const MAX_WALKERS: u32 = 7;
pub const MAX_STANDING: u32 = 8;
/// The rim walks' strollers: where their two files walk off a rim walk's middle (m), and how far
/// apart their places are.
const STROLL_OFF: f32 = 9.0;
const STROLL_PITCH: f32 = 26.0;
const STROLL_SPEED: f32 = 1.25;

/// How many of those standing about in each block of a lift's square wait at the boulevard's kerb for
/// a ride, how far in from the kerb, how far from the lift's middle the first stands (past the rank of
/// [`cab`]s, the way the traffic runs; on the other side, short of the lift) and how far apart, m.
pub const RIDERS: u32 = 2;
const RIDER_IN: f32 = 1.6;
const RIDER_PAST: f32 = 62.0;
const RIDER_SHORT: f32 = 36.0;
const RIDER_PITCH: f32 = 9.0;
/// A hail's wave, ticks.
const WAVE: u32 = 48;

/// Where the `j`th of block `id`'s people waiting for a ride stands, if it's a block of a lift's square:
/// `x`, `t` (round from the block's cell's start, so either side of Hub Gate) and their heading, looking
/// back up the road at what's coming.
fn rider_spot(id: BlockId, j: u32) -> Option<(f32, f32, f32)> {
    if !town::is_square(id) || j >= RIDERS {
        return None;
    }
    let fore = id.column == BOULEVARD_COLUMNS.0;
    // The lift is at the block's cell's start, or its end.
    let past_lift = id.cell.is_multiple_of(CELLS_PER_DISTRICT);
    // Aft of the median the traffic runs the way `t` grows; fore of it, back.
    let from = if past_lift == fore { RIDER_SHORT } else { RIDER_PAST } + RIDER_PITCH * j as f32;
    let t0 = CELL * f32::from(id.cell);
    let t = if past_lift { t0 + from } else { t0 + CELL - from };
    let (side, yaw) = if fore { (-1.0, 0.75 * PI) } else { (1.0, 1.75 * PI) };
    Some((side * (BOULEVARD_HALF + RIDER_IN), t, yaw))
}

/// Somebody waiting for a ride by a lift, who the crowd's [`each_person`] has at the kerb with an arm up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rider {
    /// Who they are ([`Person::id`]).
    pub id: u32,
    pub x: f32,
    /// Within the ring's round.
    pub t: f32,
    /// The lift whose square they wait in.
    pub lift: u16,
    /// The way their side of the road runs: 1 the way `t` grows, −1 back.
    pub dir: f32,
}

/// The person `id` names, if they're one of those waiting for a ride by a lift.
pub fn rider(id: u32) -> Option<Rider> {
    let (block, j) = (id >> 4, (id & 15).checked_sub(8)?);
    if block >= u32::from(CELLS) * u32::from(COLUMNS) {
        return None;
    }
    let at = BlockId::new((block / u32::from(COLUMNS)) as u16, (block % u32::from(COLUMNS)) as u8);
    let (x, t, _) = rider_spot(at, j)?;
    // (A lift is at each even district's start.)
    let district = at.cell / CELLS_PER_DISTRICT;
    let lift = district.div_ceil(2) % LIFTS;
    Some(Rider { id, x, t: town::wrap(t), lift, dir: if x > 0.0 { 1.0 } else { -1.0 } })
}

/// Everybody waiting for a ride by lift `k`.
pub fn each_rider(k: u16, f: &mut impl FnMut(&Rider)) {
    let start = (k % LIFTS) * 2 * CELLS_PER_DISTRICT;
    for cell in [(start + CELLS - 1) % CELLS, start] {
        for column in [BOULEVARD_COLUMNS.0, BOULEVARD_COLUMNS.1] {
            let block = u32::from(cell) * u32::from(COLUMNS) + u32::from(column);
            for j in 0..RIDERS {
                if let Some(r) = rider(block << 4 | (8 + j)) {
                    f(&r);
                }
            }
        }
    }
}

/// How many walk round block `id`, and how many stand about in it.
pub fn people_on(id: BlockId) -> (u32, u32) {
    let h = town::mix(u32::from(id.cell), u32::from(id.column), 0x9E0);
    let extra = h % 3;
    match town::block_use(id) {
        // (Those about it each have their place: `square::about`.)
        BlockUse::Square => (5 + extra, MAX_STANDING),
        BlockUse::Park => (2 + extra, (h >> 4) % 3),
        BlockUse::Place(_) => (2 + extra, 0),
        BlockUse::Frames => (h % 2, 0),
        BlockUse::Built => match town::district(id.district()).kind {
            DistrictKind::Business | DistrictKind::Midtown => (4 + extra, 0),
            DistrictKind::Civic | DistrictKind::OldTown => (3 + extra, 0),
            DistrictKind::Residential => (2 + extra, 0),
            DistrictKind::Works => (h % 3, 0),
            DistrictKind::Park | DistrictKind::Site => (extra, 0),
        },
    }
}

/// The seed of the person `id` names (their look comes from it), wherever the tick has them.
pub fn seed_of(id: u32) -> u32 {
    if id >> 28 == 0xF {
        return town::mix(0x57 + ((id >> 16) & 0xFFF), id & 0xFFFF, 0x5720);
    }
    let (block, j) = (id >> 4, id & 15);
    if j < 8 { town::mix(block, j, 0xF007) } else { town::mix(block, j - 8, 0x57A9D) }
}

/// Where `u` m round a rectangle's edge is (from its low corner, along `x` first), and the heading
/// there going that way round; `back` goes the other way.
pub(super) fn round_rect(r: &town::TownBox, u: f32, back: bool) -> (f32, f32, f32) {
    let (w, h) = (r.x1 - r.x0, r.t1 - r.t0);
    // Headings: +x is τ/4, the way `t` grows π, −x 3τ/4, back round `t` 0.
    let (x, t, yaw) = if u < w {
        (r.x0 + u, r.t0, FRAC_PI_2)
    } else if u < w + h {
        (r.x1, r.t0 + (u - w), PI)
    } else if u < 2.0 * w + h {
        (r.x1 - (u - w - h), r.t1, 3.0 * FRAC_PI_2)
    } else {
        (r.x0, r.t1 - (u - 2.0 * w - h), 0.0)
    };
    (x, t, if back { yaw + PI } else { yaw })
}

/// Everyone on foot in the town within `x0..x1` across the ring and `t0..t1` round it (any `t`) at
/// tick `tick` plus `frac` of the next: round their blocks, standing in the squares, and strolling
/// the rim walks.
pub fn each_person(x0: f32, x1: f32, t0: f32, t1: f32, tick: u32, frac: f32, f: &mut impl FnMut(&Person)) {
    let frac = frac.clamp(0.0, 1.0);
    let cells = i32::from(CELLS);
    let (c0, c1) = (floor(t0 / CELL) as i32, floor(t1 / CELL) as i32);
    for cu in c0..=c1 {
        let cell = cu.rem_euclid(cells) as u16;
        let turn = (cu - i32::from(cell)) as f32 * CELL;
        for c in 0..COLUMNS {
            let (cx0, cx1, ..) = town::column(c);
            if cx1 < x0 || cx0 > x1 {
                continue;
            }
            let id = BlockId::new(cell, c);
            let r = town::block_rect(id).inset(WALK_IN);
            let (walking, standing) = people_on(id);
            let lap_m = 2.0 * ((r.x1 - r.x0) + (r.t1 - r.t0));
            let block = u32::from(cell) * u32::from(COLUMNS) + u32::from(c);
            for j in 0..walking.min(MAX_WALKERS) {
                let seed = town::mix(block, j, 0xF007);
                let speed = 1.15 + 0.45 * town::unit(seed, 1);
                let lap = (lap_m / speed * HZ + 0.5) as u32;
                let back = seed & 1 == 1;
                // Each a file's width off the other way's, so two meeting pass.
                let lane = if back { 0.0 } else { FILE };
                let path = r.inset(lane);
                let path_m = 2.0 * ((path.x1 - path.x0) + (path.t1 - path.t0));
                let phase = (((tick % lap) as f32 + frac) / lap as f32 + town::unit(seed, 2)) % 1.0;
                let u = if back { 1.0 - phase } else { phase } * path_m;
                let (x, t, yaw) = round_rect(&path, u.min(path_m - 1e-3), back);
                let t = t + turn;
                if x < x0 || x > x1 || t < t0 || t > t1 {
                    continue;
                }
                let stride = phase * path_m / STRIDE;
                f(&Person {
                    id: block << 4 | j,
                    x,
                    t,
                    yaw,
                    speed: path_m * HZ / lap as f32,
                    stride: stride - floor(stride),
                    pose: Pose::Walk,
                    seed,
                });
            }
            for j in 0..standing.min(MAX_STANDING) {
                let seed = town::mix(block, j, 0x57A9D);
                let waiting = rider_spot(id, j);
                let about = j.checked_sub(RIDERS).and_then(|k| square::about(id, k));
                let placed = waiting.or(about.map(|(x, t, yaw, _)| (x, t, yaw)));
                let (x, t, yaw) = placed.unwrap_or_else(|| {
                    let inner = r.inset(6.0);
                    let x = inner.x0 + (inner.x1 - inner.x0) * town::unit(seed, 1);
                    let t = inner.t0 + (inner.t1 - inner.t0) * town::unit(seed, 2);
                    (x, t, town::unit(seed, 3) * 2.0 * PI)
                });
                let t = t + turn;
                if x < x0 || x > x1 || t < t0 || t > t1 {
                    continue;
                }
                // (Waving: where they are in it, each in their own time.)
                let wave = ((tick % WAVE) as f32 + frac) / WAVE as f32 + town::unit(seed, 4);
                f(&Person {
                    id: block << 4 | (8 + j),
                    x,
                    t,
                    yaw,
                    speed: 0.0,
                    stride: if waiting.is_some() { wave - floor(wave) } else { 0.0 },
                    pose: match about {
                        _ if waiting.is_some() => Pose::Hail,
                        Some((.., square::About::Sitting)) => Pose::Sit,
                        _ => Pose::Stand,
                    },
                    seed,
                });
            }
        }
    }
    // The rim walks' strollers: a file each way along each, round the whole ring.
    let slots = (ROUND / STROLL_PITCH) as u32;
    let pitch = ROUND / slots as f32;
    let lap = (ROUND / STROLL_SPEED * HZ + 0.5) as u32;
    for k in 0..4u32 {
        let side = if k < 2 { -1.0 } else { 1.0 };
        let dir = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        let x = side * (COLONY_HALF_WIDTH - 0.5 * RIM_WALK) + dir * STROLL_OFF;
        if x < x0 || x > x1 {
            continue;
        }
        let gone = ((tick % lap) as f32 + frac) / lap as f32 * ROUND;
        let off = dir * gone;
        let (i0, i1) = (floor((t0 - off) / pitch - 0.5) as i32 + 1, floor((t1 - off) / pitch - 0.5) as i32);
        for i in i0..=i1 {
            let slot = i.rem_euclid(slots as i32) as u32;
            let seed = town::mix(0x57 + k, slot, 0x5720);
            if town::unit(seed, 1) >= 0.4 {
                continue;
            }
            let stride = (gone + town::unit(seed, 2) * STRIDE) / STRIDE;
            f(&Person {
                id: 0xF000_0000 | k << 16 | slot,
                x: x + (town::unit(seed, 3) - 0.5) * 6.0,
                t: (i as f32 + 0.5) * pitch + off,
                yaw: if dir > 0.0 { PI } else { 0.0 },
                speed: ROUND * HZ / lap as f32,
                stride: stride - floor(stride),
                pose: Pose::Walk,
                seed,
            });
        }
    }
}

/// The person `id` names (`Person::id`) where the tick has them, if the town has anyone by it: the
/// same as [`each_person`] finds them, worked out for them alone.
pub fn person(id: u32, tick: u32) -> Option<Person> {
    let mut found = None;
    let mut look = |x0: f32, x1: f32, t0: f32, t1: f32| {
        each_person(x0, x1, t0, t1, tick, 0.0, &mut |p| {
            if p.id == id {
                found = Some(*p);
            }
        });
    };
    if id >> 28 == 0xF {
        // A stroller: their file's place round the ring this tick, as `each_person` has it.
        let (k, slot) = ((id >> 16) & 0xFFF, id & 0xFFFF);
        if k >= 4 {
            return None;
        }
        let slots = (ROUND / STROLL_PITCH) as u32;
        let pitch = ROUND / slots as f32;
        let lap = (ROUND / STROLL_SPEED * HZ + 0.5) as u32;
        let side = if k < 2 { -1.0 } else { 1.0 };
        let dir = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        let x = side * (COLONY_HALF_WIDTH - 0.5 * RIM_WALK) + dir * STROLL_OFF;
        let t = (slot as f32 + 0.5) * pitch + dir * (tick % lap) as f32 / lap as f32 * ROUND;
        look(x - 4.0, x + 4.0, t - 1.0, t + 1.0);
    } else {
        let block = id >> 4;
        let (cell, column) = (block / u32::from(COLUMNS), (block % u32::from(COLUMNS)) as u8);
        if cell >= u32::from(CELLS) {
            return None;
        }
        let r = town::block_rect(BlockId::new(cell as u16, column));
        // (Out to its kerbs, where those waiting for a ride stand.)
        look(r.x0 - PAVEMENT, r.x1 + PAVEMENT, r.t0 - 1.0, r.t1 + 1.0);
    }
    found.map(|p| Person { t: town::wrap(p.t), ..p })
}

/// The boulevard's kerbs, for the tests: nothing of the traffic is outside its carriageways.
pub const BOULEVARD: (f32, f32) = (MEDIAN_HALF, BOULEVARD_HALF);

/// How many parking bays there are along a cell's length of kerb, and how far apart their middles
/// are, m (the client's `town.wgsl` paints a tick between each): a whole number round the ring, so
/// the same bays whichever way round they're counted.
pub const BAYS_PER_CELL: u16 = 21;
pub const BAY: f32 = CELL / BAYS_PER_CELL as f32;
/// Bays round the ring, along each kerb.
pub const BAYS: u32 = CELLS as u32 * BAYS_PER_CELL as u32;
/// How far in from a street's kerb a parked car's middle is, m.
pub const BAY_IN: f32 = 1.5;

/// The cabs in each rank, one rank each side of the boulevard by every lift: how many, how far from the
/// lift's middle the first stands, and how far apart, m.
pub const CABS: u32 = 3;
const CAB_FROM: f32 = 26.0;
const CAB_PITCH: f32 = 9.0;
/// The ranks' column in a [`kerb`]'s id: past the last of the blocks'.
const RANK: u8 = COLUMNS;

/// Whether bay `kerb` ([`kerb`]) is a cab's, in a rank by a lift: the colony's, anyone's to take.
pub const fn is_cab(kerb: u32) -> bool {
    kerb >> 17 == RANK as u32
}

/// Cab `k` (of a side's, a lift's [`CABS`] after another) of the ranks aft of the boulevard's median, or
/// fore of it: nose the way its side is driven, past the lift.
pub fn cab(aft: bool, k: u32) -> Option<Parked> {
    if k >= u32::from(LIFTS) * CABS {
        return None;
    }
    let side = if aft { 1.0 } else { -1.0 };
    let from = CAB_FROM + CAB_PITCH * (k % CABS) as f32;
    let t = town::wrap(town::lift_t((k / CABS) as u16) + side * from);
    let kerb = kerb(RANK, aft, k);
    let x = side * (BOULEVARD_HALF - BAY_IN);
    Some(Parked { kerb, x, t, yaw: if aft { PI } else { 0.0 }, seed: town::mix(kerb, 0, 0xCAB) })
}

/// A car parked at a kerb of the streets between the town's columns of blocks, or a [`cab`] in its rank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parked {
    /// Its kerb's bay ([`kerb`]): the same car, and the same bay, for everyone.
    pub kerb: u32,
    pub x: f32,
    pub t: f32,
    /// The way it faces (the walker's yaw): its nose the way its side of the street is driven.
    pub yaw: f32,
    pub seed: u32,
}

/// The id of the bay `bay` round the ring (0 to [`BAYS`]) along the street at column `column`'s far
/// edge, on its aft side (`aft`) or its fore: which bay a parked car is in, so that which are empty
/// can be told in a few bits.
pub const fn kerb(column: u8, aft: bool, bay: u32) -> u32 {
    (((column as u32) << 1 | aft as u32) << 16) | (bay % BAYS)
}

/// Whether bay `bay` along the street at column `column`'s far edge has a car in it, on its aft side
/// or its fore, and its seed if so: one bay in three or so, but not across the cross streets at a
/// cell's ends.
fn parked_in(column: u8, aft: bool, bay: u32) -> Option<u32> {
    let cell = (bay / u32::from(BAYS_PER_CELL)) as u16;
    let row = town::block_rect(BlockId::new(cell, column));
    let along = (bay as f32 + 0.5) * BAY;
    if along < row.t0 + 10.0 || along > row.t1 - 10.0 {
        return None;
    }
    let h = town::mix(u32::from(column) * 2 + u32::from(aft), bay, 0xCA5);
    h.is_multiple_of(3).then_some(h)
}

/// Every car parked at the kerbs of the streets between the town's columns within `x0..x1` across
/// the ring and `t0..t1` round it (any `t`, either side of Hub Gate): a closed form of the place, the
/// same on every screen. One bay in three or so has a car in it, nose the way its side of the street
/// is driven (traffic keeps right). The cabs in their ranks, then by street, fore to aft, then round the
/// ring.
pub fn each_parked(x0: f32, x1: f32, t0: f32, t1: f32, f: &mut impl FnMut(&Parked)) {
    for aft in [false, true] {
        for p in (0..u32::from(LIFTS) * CABS).filter_map(|k| cab(aft, k)) {
            if p.x < x0 || p.x > x1 {
                continue;
            }
            // (In the turn of the ring asked about, whichever that is.)
            for turn in floor(t0 / ROUND) as i32..=floor(t1 / ROUND) as i32 {
                let t = p.t + turn as f32 * ROUND;
                if (t0..=t1).contains(&t) {
                    f(&Parked { t, ..p });
                }
            }
        }
    }
    let half = STREET * 0.5;
    for c in 0..COLUMNS {
        let Some(sx) = street_x(c) else { continue };
        if sx + half < x0 || sx - half > x1 {
            continue;
        }
        let (b0, b1) = (floor(t0 / BAY) as i32, -floor(-t1 / BAY) as i32);
        for g in b0..=b1 {
            let bay = g.rem_euclid(BAYS as i32) as u32;
            for side in [-1.0f32, 1.0] {
                let aft = side > 0.0;
                let Some(seed) = parked_in(c, aft, bay) else { continue };
                let (x, t) = (sx + side * (half - BAY_IN), (g as f32 + 0.5) * BAY);
                if x < x0 || x > x1 || t < t0 || t > t1 {
                    continue;
                }
                // Keeping right: on the +x side of the street's middle, the way `t` grows.
                let yaw = if aft { PI } else { 0.0 };
                f(&Parked { kerb: kerb(c, aft, bay), x, t, yaw, seed });
            }
        }
    }
}

/// The car parked in bay `kerb` ([`kerb`]), if one is: where it stands (`t` within the ring's round).
pub fn parked(kerb: u32) -> Option<Parked> {
    let (column, aft, bay) = (kerb >> 17, kerb >> 16 & 1 == 1, kerb & 0xFFFF);
    if is_cab(kerb) {
        return cab(aft, bay);
    }
    if column >= u32::from(COLUMNS) {
        return None;
    }
    let column = column as u8;
    let sx = street_x(column)?;
    if bay >= BAYS {
        return None;
    }
    let seed = parked_in(column, aft, bay)?;
    let side = if aft { 1.0 } else { -1.0 };
    let (x, t) = (sx + side * (STREET * 0.5 - BAY_IN), (bay as f32 + 0.5) * BAY);
    Some(Parked { kerb, x, t, yaw: if aft { PI } else { 0.0 }, seed })
}

/// The bay a car standing at `(x, t)` is parked in, if it's in one (its middle within a bay's
/// length and a metre of where a parked car stands), car or none.
pub fn kerb_at(x: f32, t: f32) -> Option<u32> {
    let bay = (floor(town::wrap(t) / BAY) as u32).min(BAYS - 1);
    // A rank's, by the boulevard's kerb.
    if (x.abs() - (BOULEVARD_HALF - BAY_IN)).abs() <= 1.0 {
        return (0..u32::from(LIFTS) * CABS).filter_map(|k| cab(x > 0.0, k)).find_map(|p| {
            let off = town::wrap(t - p.t + 0.5 * ROUND) - 0.5 * ROUND;
            (off.abs() <= 0.5 * BAY).then_some(p.kerb)
        });
    }
    (0..COLUMNS).find_map(|c| {
        let sx = street_x(c)?;
        let aft = x > sx;
        let side = if aft { 1.0 } else { -1.0 };
        ((x - (sx + side * (STREET * 0.5 - BAY_IN))).abs() <= 1.0).then(|| kerb(c, aft, bay))
    })
}

#[cfg(test)]
#[allow(clippy::disallowed_types, clippy::disallowed_methods, clippy::disallowed_macros)]
mod tests {
    use super::*;
    use crate::colony::town::{Ground, TownBox, ground_at};
    use alloc::vec::Vec;

    fn cars(x0: f32, x1: f32, t0: f32, t1: f32, tick: u32, frac: f32) -> Vec<Car> {
        let mut out = Vec::new();
        each_car(x0, x1, t0, t1, tick, frac, &mut |c| out.push(*c));
        out
    }

    fn people(x0: f32, x1: f32, t0: f32, t1: f32, tick: u32, frac: f32) -> Vec<Person> {
        let mut out = Vec::new();
        each_person(x0, x1, t0, t1, tick, frac, &mut |p| out.push(*p));
        out
    }

    const HALF: f32 = COLONY_HALF_WIDTH;

    #[test]
    fn every_lane_is_on_a_road_keeping_right_and_laps_the_ring_in_whole_ticks() {
        let mut n = 0;
        for k in 0..LANES {
            let l = lane(k).unwrap_or_else(|| panic!("lane {k}"));
            n += 1;
            for t in [3.0f32, 700.0, 5_000.0, ROUND - 40.0] {
                // (Not where a lift's square takes the avenue: the boulevard and the streets run on.)
                assert_eq!(ground_at(l.x, t + CELL * 0.5), Ground::Road, "lane {k} at {t}");
            }
            assert!((6.0..22.0).contains(&l.speed()), "lane {k}: {} m/s", l.speed());
            assert!(l.pitch() > 12.0 && l.slots > 100, "lane {k}");
            // A lap's worth of ticks on, the same cars in the same places.
            let (a, b) = (
                cars(l.x - 0.1, l.x + 0.1, 0.0, 900.0, 77, 0.25),
                cars(l.x - 0.1, l.x + 0.1, 0.0, 900.0, 77 + l.lap, 0.25),
            );
            assert!(!a.is_empty(), "lane {k} is empty for 900 m");
            assert_eq!(a.len(), b.len());
            for (p, q) in a.iter().zip(&b) {
                assert!(p.id == q.id && (p.t - q.t).abs() < 1e-2, "lane {k}");
            }
        }
        assert_eq!(n, LANES);
        assert!(lane(LANES).is_none());
        // Keeping right: aft of a road's middle the way `t` grows.
        let all = cars(-HALF, HALF, 0.0, 600.0, 1_000, 0.0);
        for c in &all {
            let before = cars(c.x - 0.1, c.x + 0.1, c.t - 30.0, c.t + 30.0, 999, 0.0);
            let was = before.iter().find(|b| b.id == c.id).expect("the same car a tick before");
            let went = c.t - was.t;
            assert!((went.abs() - c.speed / HZ).abs() < 2e-2, "{c:?} went {went}");
            assert_eq!(went > 0.0, c.yaw == PI, "{c:?}");
        }
        // On the boulevard, aft of the median runs the way `t` grows.
        assert!(all.iter().filter(|c| c.x.abs() < BOULEVARD_HALF).all(|c| (c.x > 0.0) == (c.yaw == PI)));
        assert!(
            all.iter().any(|c| c.kind == Kind::Watch)
                || cars(-HALF, HALF, 0.0, 4_000.0, 0, 0.0).iter().any(|c| c.kind == Kind::Watch)
        );
    }

    #[test]
    fn a_car_of_the_traffic_is_found_by_its_id_where_the_tick_has_it() {
        for tick in [0u32, 9_876, 4_000_000_000] {
            let all = cars(-HALF, HALF, 0.0, 700.0, tick, 0.0);
            assert!(!all.is_empty());
            for c in &all {
                let by_id = car(c.id, tick).expect("its place has a car");
                assert!(by_id.id == c.id && by_id.seed == c.seed && by_id.kind == c.kind && by_id.x == c.x);
                assert!((town::wrap(c.t) - by_id.t).abs() < 1e-2, "{c:?} vs {by_id:?}");
            }
        }
        // An empty place, a place past the lane's last, a lane there isn't: none.
        let l = lane(0).unwrap();
        let empty = (0..l.slots).find(|&i| town::unit(town::mix(0, i, 0xCA7), 1) >= l.fill).unwrap();
        assert!(
            car(empty, 0).is_none() && car(l.slots, 0).is_none() && car((LANES as u32) << 16, 0).is_none()
        );
    }

    #[test]
    fn cars_never_meet_and_come_back_whole_astride_hub_gate() {
        for tick in [0u32, 12_345, 4_000_000_000] {
            let all = cars(-HALF, HALF, -400.0, 400.0, tick, 0.5);
            assert!(all.len() > 60, "{} cars within 400 m of Hub Gate", all.len());
            for (i, a) in all.iter().enumerate() {
                assert!((-400.0..=400.0).contains(&a.t));
                for b in &all[i + 1..] {
                    let (dx, dt) = ((a.x - b.x).abs(), (a.t - b.t).abs());
                    assert!(dx > 3.0 || dt > 12.0, "{a:?} and {b:?}");
                }
            }
            // The same cars asked for a turn of the ring on.
            let turn = cars(-HALF, HALF, ROUND - 400.0, ROUND + 400.0, tick, 0.5);
            assert_eq!(all.len(), turn.len());
            for (a, b) in all.iter().zip(&turn) {
                assert!(a.id == b.id && (a.t + ROUND - b.t).abs() < 0.05, "{a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn cars_stand_parked_in_the_streets_bays_each_its_own_kerb() {
        let mut all = Vec::new();
        each_parked(-HALF, HALF, 0.0, ROUND, &mut |p| all.push(*p));
        // A car in about one bay in three along the blocks' sides of every street (two thirds of a
        // cell's length: none by the cross streets), both kerbs.
        let bays = (STREETS as u32 * 2 * BAYS) as f32;
        assert!(all.len() as f32 > bays * 0.19 && (all.len() as f32) < bays * 0.27, "{} cars", all.len());
        let mut kerbs: Vec<u32> = all.iter().map(|p| p.kerb).collect();
        kerbs.sort_unstable();
        kerbs.dedup();
        assert_eq!(kerbs.len(), all.len(), "two cars in one bay");
        for p in &all {
            // On a street's carriageway by its kerb, clear of every wall, nose the way its side runs.
            assert_eq!(ground_at(p.x, p.t), Ground::Road, "{p:?}");
            let q = TownBox::new(p.x - 0.9, p.x + 0.9, p.t - 2.2, p.t + 2.2, 0.1, 1.5);
            let mut clear = true;
            town::each_box(q.x0, q.x1, q.t0, q.t1, &mut |b| clear &= !b.overlaps(&q));
            assert!(clear, "{p:?} is in a wall");
            if is_cab(p.kerb) {
                continue;
            }
            let street = (0..COLUMNS).filter_map(street_x).find(|x| (p.x - x).abs() < STREET * 0.5);
            let sx = street.unwrap_or_else(|| panic!("{p:?} isn't in a street"));
            assert!(((p.x - sx).abs() - (STREET * 0.5 - BAY_IN)).abs() < 1e-3, "{p:?}");
            assert_eq!(p.x > sx, p.yaw == PI, "{p:?}");
            // Its bay names it: the same car, found by it or where it stands.
            assert_eq!(parked(p.kerb), Some(*p));
            assert_eq!(kerb_at(p.x, p.t), Some(p.kerb));
            assert_eq!(kerb_at(p.x + 0.3, p.t + 0.3 * BAY + ROUND), Some(p.kerb));
        }
        // An empty bay is named too, and has no car.
        let empty = (0..BAYS).map(|b| kerb(0, true, b)).find(|k| parked(*k).is_none()).unwrap();
        assert_eq!(kerb_at(parked_at(empty).0, parked_at(empty).1), Some(empty));
        assert_eq!(kerb_at(0.0, 300.0), None);
        // Asked for astride Hub Gate, a turn on: the same cars a turn on.
        let mut near = Vec::new();
        each_parked(-HALF, HALF, -300.0, 300.0, &mut |p| near.push(*p));
        let mut turn = Vec::new();
        each_parked(-HALF, HALF, ROUND - 300.0, ROUND + 300.0, &mut |p| turn.push(*p));
        assert!(near.len() > 30 && near.len() == turn.len());
        for (a, b) in near.iter().zip(&turn) {
            assert!(a.kerb == b.kerb && (a.t + ROUND - b.t).abs() < 0.05 && a.x == b.x, "{a:?} vs {b:?}");
        }
    }

    /// Where a car in bay `kerb` would stand.
    fn parked_at(kerb: u32) -> (f32, f32) {
        let (c, aft, bay) = ((kerb >> 17) as u8, kerb >> 16 & 1 == 1, kerb & 0xFFFF);
        let side = if aft { 1.0 } else { -1.0 };
        (street_x(c).unwrap() + side * (STREET * 0.5 - BAY_IN), (bay as f32 + 0.5) * BAY)
    }

    #[test]
    fn people_keep_to_their_blocks_and_the_rim_walks_clear_of_every_wall_and_road() {
        let mut n = 0;
        for (tick, t0) in [(0u32, -300.0f32), (9_999, 1_500.0), (700_000, 9_000.0), (31, ROUND - 200.0)] {
            let all = people(-HALF, HALF, t0, t0 + 500.0, tick, 0.3);
            assert!(all.len() > 150, "{} people in 500 m of the ring", all.len());
            for p in &all {
                let g = ground_at(p.x, p.t);
                let kerbside = p.pose == Pose::Hail && g == Ground::Pavement;
                assert!(kerbside || matches!(g, Ground::Block(_) | Ground::RimWalk), "{p:?} is on {g:?}");
                let q = TownBox::new(p.x - 0.3, p.x + 0.3, p.t - 0.3, p.t + 0.3, 0.1, 1.8);
                let mut clear = true;
                town::each_box(q.x0, q.x1, q.t0, q.t1, &mut |b| clear &= !b.overlaps(&q));
                // (Those about a square are each in their place: on a bench, behind a counter.)
                let placed = p.pose != Pose::Walk
                    && matches!(g, Ground::Block(id) if town::block_use(id) == BlockUse::Square);
                assert!(clear || placed, "{p:?} is in a wall");
                assert!((0.0..1.0).contains(&p.stride) && (t0..=t0 + 500.0).contains(&p.t));
                n += 1;
            }
            // Each one's seed is their id's.
            assert!(all.iter().all(|p| seed_of(p.id) == p.seed));
            // Nobody twice.
            let mut ids: Vec<u32> = all.iter().map(|p| p.id).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), all.len());
        }
        assert!(n > 800);
        // A walker goes on at their own pace, the way they face; someone standing stays put.
        let (a, b) = (people(-HALF, HALF, 0.0, 300.0, 500, 0.0), people(-HALF, HALF, -5.0, 305.0, 530, 0.0));
        let mut walked = 0;
        for p in &a {
            let Some(q) = b.iter().find(|q| q.id == p.id) else { continue };
            let d = libm::hypotf(q.x - p.x, q.t - p.t);
            match p.pose {
                Pose::Stand | Pose::Hail | Pose::Sit => assert!(d < 1e-3),
                Pose::Walk => {
                    // (Less across a corner of their block.)
                    assert!(d <= p.speed + 0.05 && d > p.speed * 0.6, "{p:?} went {d} m in a second");
                    walked += 1;
                }
            }
        }
        assert!(walked > 80, "{walked}");
        // The squares have people standing about.
        let (x, t) = town::out_of_the_lift(0);
        let near = people(x - 120.0, x + 120.0, t - 120.0, t + 120.0, 0, 0.0);
        assert!(near.iter().filter(|p| p.pose == Pose::Stand).count() >= 4, "round Hub Gate's lift");
    }

    /// By every lift: a rank of cabs at the kerb on each side of the boulevard, clear of the traffic, and
    /// people at the kerb past it with an arm up, each a car's width from where one would stop for them.
    #[test]
    fn cabs_stand_by_every_lift_and_people_hail_past_them() {
        for k in 0..LIFTS {
            let lift = town::lift_t(k);
            let (mut riders, mut cabs) = (Vec::new(), Vec::new());
            each_rider(k, &mut |r| riders.push(*r));
            each_parked(-BOULEVARD_HALF, BOULEVARD_HALF, lift - 60.0, lift + 60.0, &mut |p| cabs.push(*p));
            assert_eq!((riders.len(), cabs.len()), (4 * RIDERS as usize, 2 * CABS as usize), "lift {k}");
            for r in &riders {
                assert_eq!((rider(r.id), r.lift), (Some(*r), k));
                // As the crowd has them, near as wide as asked for.
                let t = lift + town::wrap(r.t - lift + 0.5 * ROUND) - 0.5 * ROUND;
                let seen = people(r.x - 1.0, r.x + 1.0, t - 1.0, t + 1.0, 77, 0.0);
                let p = seen.iter().find(|p| p.id == r.id).expect("they're in the crowd");
                assert!(p.pose == Pose::Hail && (p.x - r.x).abs() < 1e-3 && (p.t - t).abs() < 2e-2, "{p:?}");
                assert_eq!(ground_at(r.x, r.t), Ground::Pavement);
                assert!(r.x.abs() - BOULEVARD_HALF < 2.0);
            }
            for c in &cabs {
                assert!(is_cab(c.kerb) && ground_at(c.x, c.t) == Ground::Road, "{c:?}");
                assert_eq!(kerb_at(c.x, c.t), Some(c.kerb));
                let p = parked(c.kerb).unwrap();
                assert!(p.x == c.x && p.seed == c.seed);
                // Clear of the lane beside it, and nose towards the riders past it.
                let lane = MEDIAN_HALF + 15.0;
                assert!(c.x.abs() - lane > 2.5 && (c.x > 0.0) == (c.yaw == PI));
                assert!(riders.iter().any(|r| {
                    (r.x > 0.0) == (c.x > 0.0)
                        && (12.0..50.0)
                            .contains(&(r.dir * (town::wrap(r.t - c.t + 0.5 * ROUND) - 0.5 * ROUND)))
                }));
            }
        }
        assert!(
            rider(3).is_none()
                && rider(0xF000_0008).is_none()
                && cab(true, u32::from(LIFTS) * CABS).is_none()
        );
    }
}
