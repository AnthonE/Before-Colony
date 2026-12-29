//! Drawing the town's life (`bc_sim::colony::street`), the parts with no Bevy in them: what each car
//! and person looks like (its body, livery, wear, outfit and build, all from its seed), what a car
//! has lit, the `MeshTag` that carries all of it to the shader (`shaders/life_lib.wgsl` keeps the
//! same layout; a test reads it), and the keyed pools that keep an entity on the same car or person
//! while they're drawn.

use std::collections::HashMap;

use bc_sim::colony::street::Kind;
use bc_sim::colony::town::unit;
use bc_sim::content::town::DistrictKind;

use crate::life_mesh::Body;

/// The palette (sRGB, perceptual roughness): the vehicles' 0..32, the people's 32..64.
pub const PALETTE: [(f32, f32, f32, f32); 64] = [
    // 0..8: the runabouts' pale paints.
    (0.92, 0.93, 0.94, 0.3),
    (0.78, 0.8, 0.82, 0.3),
    (0.93, 0.9, 0.8, 0.3),
    (0.7, 0.8, 0.9, 0.3),
    (0.72, 0.88, 0.8, 0.3),
    (0.93, 0.9, 0.66, 0.3),
    (0.66, 0.68, 0.7, 0.28),
    (0.6, 0.8, 0.82, 0.3),
    // 8..16: the hatches' faded ones.
    (0.42, 0.12, 0.12, 0.55),
    (0.18, 0.3, 0.2, 0.55),
    (0.66, 0.52, 0.18, 0.55),
    (0.14, 0.18, 0.32, 0.55),
    (0.36, 0.25, 0.17, 0.6),
    (0.42, 0.43, 0.44, 0.55),
    (0.6, 0.22, 0.18, 0.55),
    (0.2, 0.36, 0.38, 0.55),
    // 16..20: vans.
    (0.86, 0.86, 0.84, 0.5),
    (0.76, 0.7, 0.58, 0.5),
    (0.55, 0.56, 0.57, 0.5),
    (0.8, 0.8, 0.76, 0.5),
    // 20..24: taxis, and 24 their amber band.
    (0.94, 0.94, 0.92, 0.3),
    (0.94, 0.94, 0.92, 0.3),
    (0.92, 0.88, 0.76, 0.3),
    (0.82, 0.84, 0.86, 0.3),
    (0.95, 0.62, 0.1, 0.35),
    // 25 trim, 26 glass, 27 tyres, 28 primer, 29..32 accents.
    (0.05, 0.05, 0.055, 0.6),
    (0.03, 0.04, 0.05, 0.06),
    (0.035, 0.035, 0.04, 0.9),
    (0.45, 0.46, 0.44, 0.8),
    (0.3, 0.55, 0.85, 0.35),
    (0.9, 0.45, 0.38, 0.35),
    (0.55, 0.75, 0.3, 0.35),
    // 32..44: tops (42 and 43 hi-vis).
    (0.9, 0.9, 0.88, 0.8),
    (0.62, 0.72, 0.86, 0.8),
    (0.2, 0.21, 0.23, 0.75),
    (0.13, 0.16, 0.28, 0.75),
    (0.06, 0.06, 0.07, 0.75),
    (0.7, 0.14, 0.13, 0.8),
    (0.78, 0.6, 0.2, 0.8),
    (0.36, 0.38, 0.22, 0.85),
    (0.88, 0.6, 0.66, 0.8),
    (0.15, 0.5, 0.52, 0.8),
    (0.98, 0.45, 0.08, 0.7),
    (0.85, 0.95, 0.15, 0.7),
    // 44..52: bottoms.
    (0.18, 0.26, 0.42, 0.85),
    (0.6, 0.54, 0.4, 0.85),
    (0.06, 0.06, 0.07, 0.8),
    (0.24, 0.25, 0.27, 0.8),
    (0.12, 0.14, 0.24, 0.8),
    (0.48, 0.48, 0.5, 0.85),
    (0.16, 0.3, 0.55, 0.85),
    (0.86, 0.82, 0.7, 0.85),
    // 52..56: shoes.
    (0.05, 0.05, 0.05, 0.5),
    (0.3, 0.18, 0.1, 0.6),
    (0.88, 0.88, 0.86, 0.6),
    (0.4, 0.4, 0.42, 0.6),
    // 56..60: skin.
    (0.96, 0.8, 0.69, 0.6),
    (0.85, 0.64, 0.5, 0.6),
    (0.62, 0.43, 0.3, 0.6),
    (0.38, 0.25, 0.17, 0.6),
    // 60..64: hair.
    (0.05, 0.04, 0.035, 0.7),
    (0.2, 0.12, 0.07, 0.7),
    (0.75, 0.6, 0.35, 0.7),
    (0.6, 0.6, 0.6, 0.7),
];

/// Where the people's paints start in [`PALETTE`] (a figure's tag counts from here).
pub const PEOPLE: u32 = 32;

/// Each tag's fields: their lowest bit (`life_lib.wgsl`'s `TAG_*`, `CAR_*` and `FIG_*`).
pub mod tag {
    /// A car's paint and second paint (palette indices, 5 bits each).
    pub const CAR_PAINT: u32 = 0;
    pub const CAR_PAINT2: u32 = 5;
    /// A car's lamps on, braking, indicator (2 bits: 0 none, 1 left, 2 right), parked, sign lit.
    pub const CAR_LAMPS: u32 = 10;
    pub const CAR_BRAKE: u32 = 11;
    pub const CAR_BLINK: u32 = 12;
    pub const CAR_PARKED: u32 = 14;
    pub const CAR_SIGN: u32 = 15;
    /// How worn it is (3 bits, 0 new to 7).
    pub const CAR_WEAR: u32 = 16;
    /// A figure's top and bottom (5 bits each, from [`super::PEOPLE`]), skin, hair and shoes (2 bits
    /// each: the palette's fours).
    pub const FIG_TOP: u32 = 0;
    pub const FIG_BOTTOM: u32 = 5;
    pub const FIG_SKIN: u32 = 10;
    pub const FIG_HAIR: u32 = 12;
    pub const FIG_SHOES: u32 = 14;
    /// Both: how much of it is there (4 bits, 15 all of it: the shader's dither), and its seed
    /// (8 bits: an indicator's beat, a panel's shade).
    pub const TAG_FADE: u32 = 19;
    pub const TAG_SEED: u32 = 23;
}

/// The palette's runs: where each starts.
pub mod paint {
    pub const RUNABOUT: u32 = 0;
    pub const HATCH: u32 = 8;
    pub const VAN: u32 = 16;
    pub const TAXI: u32 = 20;
    pub const AMBER: u32 = 24;
    pub const PRIMER: u32 = 28;
    pub const ACCENT: u32 = 29;
    pub const TOPS: u32 = 32;
    pub const BOTTOMS: u32 = 44;
    pub const SHOES: u32 = 52;
    pub const SKIN: u32 = 56;
    pub const HAIR: u32 = 60;
}

/// A fade in sixteenths, 15 for all of it.
fn fade_bits(fade: f32) -> u32 {
    (fade.clamp(0.0, 1.0) * 15.0).round() as u32
}

/// What a car has lit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lights {
    pub lamps: bool,
    pub brake: bool,
    /// The indicator lit this moment: 0 none, 1 left, 2 right.
    pub blink: u8,
    pub parked: bool,
    pub sign: bool,
}

/// The indicators' beat, Hz.
pub const BLINK_HZ: f64 = 1.5;

/// How far through the indicators' beat the clock `seconds` is, 0..1.
pub fn beat(seconds: f64) -> f32 {
    (seconds * BLINK_HZ).rem_euclid(1.0) as f32
}

/// A vehicle's look: its body, paints (palette indices) and wear (0..7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Livery {
    pub body: Body,
    pub paint: u32,
    pub paint2: u32,
    pub wear: u8,
}

/// How `kind` with `seed` looks in district `district`: a car is a clean runabout more often in the
/// offices, an old hatch more often by the works; worn more by the works, and in older bodies. The
/// Watch's own: white, a blue band, its roof's bar lit.
pub fn livery(kind: Kind, seed: u32, district: DistrictKind) -> Livery {
    use DistrictKind as D;
    let (works, offices) = match district {
        D::Works | D::Site => (true, false),
        D::Business | D::Civic => (false, true),
        _ => (false, false),
    };
    let body = match kind {
        Kind::Watch => {
            return Livery { body: Body::Taxi, paint: paint::RUNABOUT, paint2: paint::ACCENT, wear: 0 };
        }
        Kind::Taxi => Body::Taxi,
        Kind::Van => Body::Van,
        Kind::Car => {
            let share = 0.7 + if works { -0.2 } else { 0.0 } + if offices { 0.1 } else { 0.0 };
            if unit(seed, 11) < share { Body::Runabout } else { Body::Hatch }
        }
    };
    let pick = |n: u32, k: u32| (seed >> k) % n;
    let (paint, paint2) = match body {
        Body::Runabout => {
            let p = paint::RUNABOUT + pick(8, 0);
            (p, if pick(2, 5) == 0 { paint::ACCENT + pick(3, 3) } else { paint::RUNABOUT })
        }
        Body::Hatch => {
            let p = paint::HATCH + pick(8, 0);
            // The odd door: primer, or another car's.
            let odd = match pick(10, 3) {
                0 => paint::PRIMER,
                1 => paint::HATCH + pick(8, 7),
                _ => p,
            };
            (p, odd)
        }
        Body::Taxi => (paint::TAXI + pick(4, 0), paint::AMBER),
        Body::Van => {
            let p = paint::VAN + pick(4, 0);
            (p, p)
        }
    };
    let by_body = match body {
        Body::Runabout => -2,
        Body::Taxi => -1,
        Body::Hatch | Body::Van => 1,
    };
    let jitter = pick(3, 9) as i32 - 1;
    let wear = (1 + if works { 2 } else { 0 } - i32::from(offices) + by_body + jitter).clamp(0, 7) as u8;
    Livery { body, paint, paint2, wear }
}

/// A car's `MeshTag`: its livery, lights, fade (0..1) and seed.
pub fn car_tag(l: &Livery, lit: Lights, fade: f32, seed: u32) -> u32 {
    (l.paint & 31) << tag::CAR_PAINT
        | (l.paint2 & 31) << tag::CAR_PAINT2
        | u32::from(lit.lamps) << tag::CAR_LAMPS
        | u32::from(lit.brake) << tag::CAR_BRAKE
        | u32::from(lit.blink & 3) << tag::CAR_BLINK
        | u32::from(lit.parked) << tag::CAR_PARKED
        | u32::from(lit.sign) << tag::CAR_SIGN
        | u32::from(l.wear.min(7)) << tag::CAR_WEAR
        | fade_bits(fade) << tag::TAG_FADE
        | (seed & 255) << tag::TAG_SEED
}

/// How people dress in a district: 0 as they like, 1 for the office, 2 for work, 3 for leisure.
pub fn dress(district: DistrictKind) -> u8 {
    use DistrictKind as D;
    match district {
        D::Business | D::Civic => 1,
        D::Works | D::Site => 2,
        D::Park | D::Residential => 3,
        D::Midtown | D::OldTown => 0,
    }
}

/// What somebody wears: their cut (`life_mesh::CUTS`: 0 trousers, 1 a skirt), and their top, bottom,
/// skin, hair and shoes (palette indices).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outfit {
    pub cut: usize,
    pub top: u32,
    pub bottom: u32,
    pub skin: u32,
    pub hair: u32,
    pub shoes: u32,
}

/// Somebody's outfit, from their seed and how their district dresses ([`dress`]).
pub fn outfit(seed: u32, dress: u8) -> Outfit {
    let pick = |list: &[u32], k: u32| list[(unit(seed, k) * list.len() as f32) as usize % list.len()];
    let (skirts, tops, bottoms): (f32, &[u32], &[u32]) = match dress {
        1 => (0.3, &[0, 0, 1, 2, 3], &[46, 47, 48]),
        2 => (0.05, &[10, 11, 7, 9, 2], &[50, 45, 44]),
        3 => (0.4, &[0, 1, 5, 6, 8, 9], &[51, 44, 45]),
        _ => (0.3, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], &[44, 45, 46, 49]),
    };
    Outfit {
        cut: usize::from(unit(seed, 21) < skirts),
        top: paint::TOPS + pick(tops, 22),
        bottom: pick(bottoms, 23),
        skin: paint::SKIN + pick(&[0, 1, 2, 3], 24),
        hair: paint::HAIR + pick(&[0, 0, 1, 1, 2, 3], 25),
        shoes: paint::SHOES + pick(&[0, 0, 1, 2, 3], 26),
    }
}

/// A figure's `MeshTag`: its outfit, fade (0..1) and seed.
pub fn figure_tag(o: &Outfit, fade: f32, seed: u32) -> u32 {
    ((o.top - PEOPLE) & 31) << tag::FIG_TOP
        | ((o.bottom - PEOPLE) & 31) << tag::FIG_BOTTOM
        | ((o.skin - paint::SKIN) & 3) << tag::FIG_SKIN
        | ((o.hair - paint::HAIR) & 3) << tag::FIG_HAIR
        | ((o.shoes - paint::SHOES) & 3) << tag::FIG_SHOES
        | fade_bits(fade) << tag::TAG_FADE
        | (seed & 255) << tag::TAG_SEED
}

/// Somebody's build: how wide (0.9 to 1, never wider than the figure, which fills the walkers'
/// radius) and how tall (0.92 to 1.08) beside the figure as made.
pub fn build(seed: u32) -> (f32, f32) {
    (0.9 + 0.1 * unit(seed, 31), 0.92 + 0.16 * unit(seed, 32))
}

// ---- Who's drawn ------------------------------------------------------------------------------

/// A pool's entities by who they show: an id chosen again keeps last frame's entity, a new one
/// takes the lowest free, so a parked car's entity isn't touched while it stays drawn.
#[derive(Debug, Default)]
pub struct Slots {
    held: Vec<Option<u64>>,
    by_id: HashMap<u64, usize>,
    wanted: Vec<bool>,
    fresh: Vec<usize>,
}

impl Slots {
    pub fn new(size: usize) -> Self {
        Slots {
            held: vec![None; size],
            by_id: HashMap::with_capacity(size * 2),
            wanted: vec![false; size],
            fresh: Vec::with_capacity(size),
        }
    }

    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// Who slot `i` shows, if anyone.
    pub fn held(&self, i: usize) -> Option<u64> {
        self.held[i]
    }

    /// Gives each of `ids` (distinct; at most the pool's size are seated) a slot, in `out` by
    /// `ids`' order (`usize::MAX` for any past the pool's size); frees the rest.
    pub fn assign(&mut self, ids: &[u64], out: &mut Vec<usize>) {
        out.clear();
        self.wanted.iter_mut().for_each(|w| *w = false);
        self.fresh.clear();
        let n = ids.len().min(self.held.len());
        for (k, id) in ids[..n].iter().enumerate() {
            match self.by_id.get(id) {
                Some(&i) => {
                    self.wanted[i] = true;
                    out.push(i);
                }
                None => {
                    self.fresh.push(k);
                    out.push(usize::MAX);
                }
            }
        }
        for i in 0..self.held.len() {
            if !self.wanted[i]
                && let Some(id) = self.held[i].take()
            {
                self.by_id.remove(&id);
            }
        }
        let mut free = 0;
        for &k in &self.fresh {
            while self.held[free].is_some() {
                free += 1;
            }
            self.held[free] = Some(ids[k]);
            self.by_id.insert(ids[k], free);
            out[k] = free;
        }
        out.resize(ids.len(), usize::MAX);
    }
}

// ---- A frame's choice --------------------------------------------------------------------------

/// A level of detail's pool: how many it holds at most, and how far it reaches (m, from the eye).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub cap: usize,
    pub reach: f32,
}

/// What a graphics tier draws of the town's life: the people asked for (half the side of the
/// square round the eye, m), and each pool's level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LifeTier {
    pub people: f32,
    pub near_people: Level,
    pub mid_people: Level,
    pub near_cars: Level,
    /// The rings' cars past the near pool (two boxes and their lamps).
    pub mid_cars: Level,
    /// The cars parked for good past the near pool.
    pub bay_cars: Level,
}

const fn level(cap: usize, reach: f32) -> Level {
    Level { cap, reach }
}

/// The tiers' life, Low to Ultra (the pools are made at Ultra's caps).
pub const TIERS: [LifeTier; 4] = [
    LifeTier {
        people: 60.0,
        near_people: level(24, 30.0),
        mid_people: level(40, 60.0),
        near_cars: level(12, 40.0),
        mid_cars: level(24, 150.0),
        bay_cars: level(24, 50.0),
    },
    LifeTier {
        people: 90.0,
        near_people: level(48, 45.0),
        mid_people: level(96, 90.0),
        near_cars: level(24, 70.0),
        mid_cars: level(64, 250.0),
        bay_cars: level(64, 110.0),
    },
    LifeTier {
        people: 130.0,
        near_people: level(96, 60.0),
        mid_people: level(192, 130.0),
        near_cars: level(40, 110.0),
        mid_cars: level(128, 400.0),
        bay_cars: level(128, 200.0),
    },
    LifeTier {
        people: 180.0,
        near_people: level(144, 80.0),
        mid_people: level(288, 180.0),
        near_cars: level(64, 150.0),
        mid_cars: level(192, 600.0),
        bay_cars: level(192, 300.0),
    },
];

impl LifeTier {
    /// Each pool's level, by index.
    pub fn levels(&self) -> [Level; 5] {
        [self.near_people, self.mid_people, self.near_cars, self.mid_cars, self.bay_cars]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: &str = include_str!("../../bc-client/src/shaders/life_lib.wgsl");

    fn constant(name: &str) -> u32 {
        let line = LIB
            .lines()
            .find(|l| l.trim_start().starts_with(&format!("const {name}:")))
            .unwrap_or_else(|| panic!("no {name} in life_lib.wgsl"));
        let v = line.split('=').nth(1).unwrap().trim().trim_end_matches(';').trim().trim_end_matches('u');
        v.parse().unwrap_or_else(|_| panic!("{name} = {v}"))
    }

    #[test]
    fn the_shader_keeps_these_numbers() {
        use crate::life_mesh::slot;
        for (name, v) in [
            ("CAR_PAINT", tag::CAR_PAINT),
            ("CAR_PAINT2", tag::CAR_PAINT2),
            ("CAR_LAMPS", tag::CAR_LAMPS),
            ("CAR_BRAKE", tag::CAR_BRAKE),
            ("CAR_BLINK", tag::CAR_BLINK),
            ("CAR_PARKED", tag::CAR_PARKED),
            ("CAR_SIGN", tag::CAR_SIGN),
            ("CAR_WEAR", tag::CAR_WEAR),
            ("FIG_TOP", tag::FIG_TOP),
            ("FIG_BOTTOM", tag::FIG_BOTTOM),
            ("FIG_SKIN", tag::FIG_SKIN),
            ("FIG_HAIR", tag::FIG_HAIR),
            ("FIG_SHOES", tag::FIG_SHOES),
            ("TAG_FADE", tag::TAG_FADE),
            ("TAG_SEED", tag::TAG_SEED),
            ("PEOPLE", PEOPLE),
            ("SKIN", paint::SKIN),
            ("HAIR", paint::HAIR),
            ("SHOES", paint::SHOES),
            ("TRIM", 25),
            ("GLASS", 26),
            ("TYRE", 27),
            ("SLOT_PAINT", slot::PAINT.into()),
            ("SLOT_PAINT2", slot::PAINT2.into()),
            ("SLOT_TRIM", slot::TRIM.into()),
            ("SLOT_GLASS", slot::GLASS.into()),
            ("SLOT_TYRE", slot::TYRE.into()),
            ("SLOT_HEAD", slot::HEAD.into()),
            ("SLOT_TAIL", slot::TAIL.into()),
            ("SLOT_BLINK_L", slot::BLINK_L.into()),
            ("SLOT_BLINK_R", slot::BLINK_R.into()),
            ("SLOT_DRIVER", slot::DRIVER.into()),
            ("SLOT_SIGN", slot::SIGN.into()),
            ("SLOT_TOP", slot::TOP.into()),
            ("SLOT_BOTTOM", slot::BOTTOM.into()),
            ("SLOT_SKIN", slot::SKIN.into()),
            ("SLOT_HAIR", slot::HAIR.into()),
            ("SLOT_SHOES", slot::SHOES.into()),
        ] {
            assert_eq!(constant(name), v, "{name}");
        }
        // The trim, glass and tyres' paints are where the shader looks for them.
        assert_eq!(PALETTE[25].0, 0.05);
        assert_eq!(PALETTE[26].3, 0.06);
    }

    /// Reads a field back out of a tag.
    fn field(t: u32, at: u32, bits: u32) -> u32 {
        (t >> at) & ((1 << bits) - 1)
    }

    #[test]
    fn tags_round_trip() {
        for seed in [0u32, 1, 77, 255, 1 << 20, u32::MAX] {
            for kind in [Kind::Car, Kind::Taxi, Kind::Van] {
                let l = livery(kind, seed, DistrictKind::Works);
                assert_eq!(l.body.kind(), kind);
                let lit = Lights {
                    lamps: true,
                    brake: seed % 2 == 0,
                    blink: (seed % 3) as u8,
                    parked: false,
                    sign: true,
                };
                for fade in [0.0f32, 0.5, 1.0] {
                    let t = car_tag(&l, lit, fade, seed);
                    assert_eq!(field(t, tag::CAR_PAINT, 5), l.paint);
                    assert_eq!(field(t, tag::CAR_PAINT2, 5), l.paint2);
                    assert_eq!(field(t, tag::CAR_LAMPS, 1), 1);
                    assert_eq!(field(t, tag::CAR_BRAKE, 1), u32::from(lit.brake));
                    assert_eq!(field(t, tag::CAR_BLINK, 2), u32::from(lit.blink));
                    assert_eq!(field(t, tag::CAR_PARKED, 1), 0);
                    assert_eq!(field(t, tag::CAR_SIGN, 1), 1);
                    assert_eq!(field(t, tag::CAR_WEAR, 3), u32::from(l.wear));
                    assert_eq!(field(t, tag::TAG_FADE, 4), (fade * 15.0).round() as u32);
                    assert_eq!(field(t, tag::TAG_SEED, 8), seed & 255);
                }
            }
            for d in 0..4 {
                let o = outfit(seed, d);
                let t = figure_tag(&o, 1.0, seed);
                assert!(
                    o.top >= paint::TOPS
                        && o.top < paint::BOTTOMS
                        && o.bottom >= paint::BOTTOMS
                        && o.bottom < paint::SHOES
                );
                assert_eq!(field(t, tag::FIG_TOP, 5) + PEOPLE, o.top);
                assert_eq!(field(t, tag::FIG_BOTTOM, 5) + PEOPLE, o.bottom);
                assert_eq!(field(t, tag::FIG_SKIN, 2) + paint::SKIN, o.skin);
                assert_eq!(field(t, tag::FIG_HAIR, 2) + paint::HAIR, o.hair);
                assert_eq!(field(t, tag::FIG_SHOES, 2) + paint::SHOES, o.shoes);
                assert_eq!(field(t, tag::TAG_FADE, 4), 15);
                assert!(o.cut < crate::life_mesh::CUTS);
            }
            let (w, h) = build(seed);
            assert!((0.9..=1.0).contains(&w) && (0.92..=1.08).contains(&h));
        }
    }

    #[test]
    fn slots_are_stable_and_bounded() {
        let mut slots = Slots::new(4);
        let mut out = Vec::new();
        slots.assign(&[10, 20, 30], &mut out);
        assert_eq!(out, vec![0, 1, 2]);
        // 20 stays where it was; 10 leaves; 40 and 50 take the free ones; 60 doesn't fit.
        slots.assign(&[20, 40, 30, 50, 60], &mut out);
        assert_eq!(out, vec![1, 0, 2, 3, usize::MAX]);
        assert_eq!(slots.held(1), Some(20));
        slots.assign(&[20, 40, 30, 50], &mut out);
        assert_eq!(out, vec![1, 0, 2, 3], "the same set keeps its slots");
        slots.assign(&[], &mut out);
        assert!(out.is_empty() && (0..4).all(|i| slots.held(i).is_none()));
    }
}
