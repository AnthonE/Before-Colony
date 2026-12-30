//! The colony's colour script: the light, the air and the picture in the ring's town at every hour,
//! from one table, so the hours are tuned in one place.
//!
//! - **The hour is read from the louvres.** The light's height (`Day::sun_elev`) sets its colour:
//!   gold when it's low, pale at noon; the morning's keys and the evening's differ (rose dawn and
//!   cool gold, amber afternoon and magenta dusk), split at noon by `Day::phase`. How much light
//!   there is follows what the louvres throw in (`Day::daylight`), whatever shape the day's curve
//!   takes. Night is where the daylight runs out: its own deep blue, warm windows and the lamps'
//!   glow in the haze.
//! - **Physical units.** Lux for the sun, nits for the sky and the haze (unexposed), EV100 for the
//!   camera, which meters the light as an eye would and then leans darker at the golden hour and
//!   dusk to keep their colour.
//! - **What it drives** (`town::light_town`): the Sun and the ambient, the camera's exposure, its
//!   grade and its bloom (HDR tiers; the Low tier has neither HDR nor bloom, and grades in its
//!   shaders), the ceiling's glass and the haze.

use bc_sim::colony::time::Day;
use bevy::math::Vec3;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

/// Sunlight through the mirrors at noon, lux.
pub const NOON_LUX: f32 = 62_000.0;
/// The sky's light at noon, nits: the haze and the ceiling's glow together.
pub const NOON_SKY: f32 = 3_000.0;
/// The camera at noon and at night, EV100.
pub const EV_NOON: f32 = 14.5;
pub const EV_NIGHT: f32 = 8.5;
/// Where noon falls in the day (`Day::phase`; `colony::time`'s dawn plus half its day, which is half
/// its light, dawn to dusk, in pass 1.0's reshaped day too: tick 36,000 of 86,400): the morning's
/// keys before it, the evening's after. Both meet at noon, so the seam doesn't show.
pub const NOON_PHASE: f32 = (7_200.0 + 28_800.0) / 86_400.0;
/// Below this much daylight the night's look takes over.
const DUSKFALL: f32 = 0.03;

/// A section of the grade (shadows, midtones or highlights).
#[derive(Clone, Copy, Debug)]
struct Tone {
    saturation: f32,
    contrast: f32,
    lift: f32,
}

impl Tone {
    const fn new(saturation: f32, contrast: f32, lift: f32) -> Self {
        Self { saturation, contrast, lift }
    }

    fn mix(self, o: Self, t: f32) -> Self {
        Self {
            saturation: lerp(self.saturation, o.saturation, t),
            contrast: lerp(self.contrast, o.contrast, t),
            lift: lerp(self.lift, o.lift, t),
        }
    }

    fn section(self) -> ColorGradingSection {
        ColorGradingSection {
            saturation: self.saturation,
            contrast: self.contrast,
            lift: self.lift,
            ..Default::default()
        }
    }
}

/// The picture's grade at a key: white balance and its three sections.
#[derive(Clone, Copy, Debug)]
struct Grade {
    temperature: f32,
    tint: f32,
    shadows: Tone,
    midtones: Tone,
    highlights: Tone,
    /// Bloom's intensity (`Bloom::NATURAL` is 0.15).
    bloom: f32,
}

impl Grade {
    fn mix(self, o: Self, t: f32) -> Self {
        Self {
            temperature: lerp(self.temperature, o.temperature, t),
            tint: lerp(self.tint, o.tint, t),
            shadows: self.shadows.mix(o.shadows, t),
            midtones: self.midtones.mix(o.midtones, t),
            highlights: self.highlights.mix(o.highlights, t),
            bloom: lerp(self.bloom, o.bloom, t),
        }
    }
}

/// One key of the script, at a height of the light. Light is per unit of daylight.
#[derive(Clone, Copy, Debug)]
struct Key {
    /// The light's elevation, degrees.
    elev: f32,
    /// The sun's colour (linear, brightest channel 1) and its share of [`NOON_LUX`].
    sun: Vec3,
    lux: f32,
    /// The sky's colour (linear) and its share of [`NOON_SKY`].
    sky: Vec3,
    sky_share: f32,
    /// The haze's density at the floor, /m.
    density: f32,
    /// The glow of the glass overhead (nits).
    glow: Vec3,
    /// Leaning the camera off what the light alone would set, EV (negative: darker).
    ev_bias: f32,
    grade: Grade,
}

impl Key {
    fn mix(&self, o: &Self, t: f32) -> Self {
        Self {
            elev: lerp(self.elev, o.elev, t),
            sun: self.sun.lerp(o.sun, t),
            lux: lerp(self.lux, o.lux, t),
            sky: self.sky.lerp(o.sky, t),
            sky_share: lerp(self.sky_share, o.sky_share, t),
            density: lerp(self.density, o.density, t),
            glow: self.glow.lerp(o.glow, t),
            ev_bias: lerp(self.ev_bias, o.ev_bias, t),
            grade: self.grade.mix(o.grade, t),
        }
    }
}

/// Noon: pale, hazy blue-white; the light straight down, the windows burning white. (The day's
/// keys lift their shadows a touch, as the golden hours' do: through ACES's toe, faces turned from
/// the light overhead, people's among them, went murky.)
const NOON: Key = Key {
    elev: 90.0,
    sun: Vec3::new(1.0, 0.96, 0.9),
    lux: 1.0,
    sky: Vec3::new(0.68, 0.78, 1.0),
    sky_share: 1.0,
    density: 1.5e-4,
    glow: Vec3::new(21_000.0, 26_200.0, 32_000.0),
    ev_bias: 0.0,
    grade: Grade {
        temperature: 0.0,
        tint: 0.0,
        shadows: Tone::new(1.02, 1.04, 0.008),
        midtones: Tone::new(1.1, 1.1, 0.0),
        highlights: Tone::new(0.95, 1.0, 0.0),
        bloom: 0.1,
    },
};

/// Late morning: clearing, still a little cool.
const MORNING: Key = Key {
    elev: 40.0,
    sun: Vec3::new(1.0, 0.94, 0.86),
    lux: 0.95,
    sky: Vec3::new(0.7, 0.78, 1.0),
    sky_share: 0.85,
    density: 1.65e-4,
    glow: Vec3::new(19_600.0, 23_500.0, 28_000.0),
    ev_bias: 0.0,
    grade: Grade {
        temperature: 0.008,
        tint: 0.004,
        shadows: Tone::new(1.03, 1.04, 0.008),
        midtones: Tone::new(1.1, 1.09, 0.0),
        highlights: Tone::new(0.95, 1.0, 0.0),
        bloom: 0.12,
    },
};

/// The morning's golden hour: cool gold through the last of the mist.
const MORNING_GOLD: Key = Key {
    elev: 13.0,
    sun: Vec3::new(1.0, 0.82, 0.6),
    lux: 0.8,
    sky: Vec3::new(0.64, 0.7, 1.0),
    sky_share: 0.62,
    density: 2.0e-4,
    glow: Vec3::new(18_000.0, 15_800.0, 13_000.0),
    ev_bias: -0.1,
    grade: Grade {
        temperature: 0.025,
        tint: 0.015,
        shadows: Tone::new(1.1, 1.0, 0.008),
        midtones: Tone::new(1.07, 1.05, 0.0),
        highlights: Tone::new(1.0, 1.0, 0.0),
        bloom: 0.15,
    },
};

/// Dawn: the mirrors cracking open, rose light low along the axis, mist on the floor.
const DAWN: Key = Key {
    elev: 3.0,
    sun: Vec3::new(1.0, 0.64, 0.56),
    lux: 0.55,
    sky: Vec3::new(0.6, 0.65, 1.0),
    sky_share: 0.5,
    density: 2.6e-4,
    glow: Vec3::new(9_000.0, 6_300.0, 6_800.0),
    ev_bias: -0.25,
    grade: Grade {
        temperature: -0.015,
        tint: 0.03,
        shadows: Tone::new(1.08, 1.0, 0.012),
        midtones: Tone::new(1.03, 1.03, 0.0),
        highlights: Tone::new(0.95, 1.0, 0.0),
        bloom: 0.18,
    },
};

/// Early afternoon: the light starting to warm.
const AFTERNOON: Key = Key {
    elev: 40.0,
    sun: Vec3::new(1.0, 0.9, 0.78),
    lux: 0.95,
    sky: Vec3::new(0.7, 0.76, 1.0),
    sky_share: 0.85,
    density: 1.5e-4,
    glow: Vec3::new(20_200.0, 23_200.0, 28_000.0),
    ev_bias: 0.0,
    grade: Grade {
        temperature: 0.015,
        tint: 0.0,
        shadows: Tone::new(1.04, 1.04, 0.008),
        midtones: Tone::new(1.1, 1.09, 0.0),
        highlights: Tone::new(0.95, 1.0, 0.0),
        bloom: 0.12,
    },
};

/// The afternoon's golden hour: long amber light down the axis, violet shadows.
const GOLDEN: Key = Key {
    elev: 15.0,
    sun: Vec3::new(1.0, 0.7, 0.42),
    lux: 0.8,
    sky: Vec3::new(0.6, 0.62, 1.0),
    sky_share: 0.55,
    density: 1.6e-4,
    glow: Vec3::new(18_000.0, 13_000.0, 7_400.0),
    ev_bias: -0.2,
    grade: Grade {
        temperature: 0.04,
        tint: 0.0,
        shadows: Tone::new(1.15, 1.0, 0.012),
        midtones: Tone::new(1.1, 1.06, 0.0),
        highlights: Tone::new(1.0, 1.0, 0.0),
        bloom: 0.17,
    },
};

/// Dusk: the mirrors closing, magenta haze, the last red light, the lamps coming on.
const DUSK: Key = Key {
    elev: 4.0,
    sun: Vec3::new(1.0, 0.45, 0.32),
    lux: 0.6,
    sky: Vec3::new(0.78, 0.56, 1.0),
    sky_share: 0.5,
    density: 1.8e-4,
    glow: Vec3::new(8_000.0, 4_400.0, 5_100.0),
    ev_bias: -0.35,
    grade: Grade {
        temperature: 0.015,
        tint: 0.045,
        shadows: Tone::new(1.15, 1.0, 0.018),
        midtones: Tone::new(1.1, 1.05, 0.0),
        highlights: Tone::new(1.05, 1.0, 0.0),
        bloom: 0.22,
    },
};

/// The morning's keys and the evening's, by the light's elevation (rising).
const MORNING_KEYS: [Key; 4] = [DAWN, MORNING_GOLD, MORNING, NOON];
const EVENING_KEYS: [Key; 4] = [DUSK, GOLDEN, AFTERNOON, NOON];

/// Night: no sun; deep blue, warm windows and cold signs, the lamps' glow low in the
/// haze. These are floors: the day's light adds to them.
const NIGHT_SKY: Vec3 = Vec3::new(0.36, 0.38, 1.0);
const NIGHT_SKY_NITS: f32 = 30.0;
const NIGHT_DENSITY: f32 = 1.4e-4;
const NIGHT_GRADE: Grade = Grade {
    temperature: -0.02,
    tint: 0.012,
    shadows: Tone::new(1.1, 1.0, 0.01),
    midtones: Tone::new(1.0, 1.08, 0.0),
    highlights: Tone::new(1.1, 1.0, 0.0),
    bloom: 0.3,
};

/// The colony's look at an hour.
#[derive(Clone, Debug)]
pub struct Look {
    /// The key light: colour (linear, brightest channel 1) and illuminance square to it, lux.
    pub sun: Vec3,
    pub lux: f32,
    /// The sky's light, the ambient: colour (linear) and luminance, nits.
    pub sky: Vec3,
    pub sky_nits: f32,
    /// The haze's density at the floor, /m.
    pub density: f32,
    /// The glow of the glass overhead by day (nits).
    pub glow: Vec3,
    /// The camera's exposure outdoors, EV100.
    pub ev: f32,
    /// The picture's grade (its white balance and sections; `camera::pilot_effects` owns its
    /// exposure and post-saturation) and bloom's intensity.
    pub grading: ColorGrading,
    pub bloom: f32,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The keys either side of `elev` (degrees), eased between (each key holds a while).
fn key_at(keys: &[Key; 4], elev: f32) -> Key {
    if elev <= keys[0].elev {
        return keys[0];
    }
    for w in keys.windows(2) {
        if elev <= w[1].elev {
            return w[0].mix(&w[1], smoothstep(w[0].elev, w[1].elev, elev));
        }
    }
    keys[3]
}

/// How much of the daylight a camera metering the town sees, by the light's height: with it low, the
/// ground is mostly in shade (but not all the way: the walls catch it).
fn metered(elev: f32) -> f32 {
    0.35 + 0.65 * elev.sin().max(0.0)
}

/// The colony's look at hour `d`.
pub fn look(d: &Day) -> Look {
    let elev = d.sun_elev.to_degrees();
    let evening = smoothstep(NOON_PHASE - 0.02, NOON_PHASE + 0.02, d.phase);
    let key = key_at(&MORNING_KEYS, elev).mix(&key_at(&EVENING_KEYS, elev), evening);
    let day = d.daylight.clamp(0.0, 1.0);
    let night = 1.0 - smoothstep(0.0, DUSKFALL, day);
    let lux = NOON_LUX * key.lux * day;
    let sky = key.sky * (NOON_SKY * key.sky_share * day) + NIGHT_SKY * NIGHT_SKY_NITS;
    let sky_nits = sky.max_element();
    let grade = key.grade.mix(NIGHT_GRADE, night);
    let floor = 2f32.powf(EV_NIGHT - EV_NOON);
    // The camera never opens up past night's exposure.
    let ev = (EV_NOON + (day * key.lux * metered(d.sun_elev) + floor).log2() + key.ev_bias * (1.0 - night))
        .max(EV_NIGHT);
    Look {
        sun: key.sun,
        lux,
        sky: sky / sky_nits,
        sky_nits,
        density: lerp(key.density, NIGHT_DENSITY, night),
        glow: key.glow * day,
        ev,
        grading: ColorGrading {
            global: ColorGradingGlobal {
                temperature: grade.temperature,
                tint: grade.tint,
                ..Default::default()
            },
            shadows: grade.shadows.section(),
            midtones: grade.midtones.section(),
            highlights: grade.highlights.section(),
        },
        bloom: grade.bloom,
    }
}
