//! The instruments' readings (`docs/UI.md`, "The HUD in a suit"): what the cockpit's dash and, seen
//! from outside, the rings round the sight show, as numbers and gauges, apart from how they're drawn
//! (`bc-client`'s `instruments` and `sight`). The game reads them off the suit (`hud::update_hud`), the
//! showcase makes them up.
//!
//! What's read is a table's rows (a key, a label, a bar, a number, a state). What's drawn is less: a
//! weapon is a [`Column`] ([`Readings::columns`]), the suit its worst parts ([`Readings::hurt`]) and
//! the gauges that matter ([`Readings::gauges`]). The gauges are lit segments.

/// What a colour means (`docs/UI.md`, rule 2): cyan what is, amber what to do, red what's wrong,
/// green what was gained; the label blue and white for the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    Label,
    /// What's there but doesn't matter now (a weapon cycling, a full tank).
    Dim,
    Cyan,
    Amber,
    Red,
    Green,
}

/// A gauge: a bar of segments, or a dial's ring of them, lit to `full`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gauge {
    /// How full, 0..1.
    pub full: f32,
    pub segments: u8,
    pub tone: Tone,
    /// A mark across it (0..1): the speed dial's cruise, the G dial's tolerance.
    pub mark: Option<f32>,
    /// From here on (0..1) its track is red: past what the pilot bears.
    pub red_from: Option<f32>,
}

impl Gauge {
    /// A gauge of `segments`, `full`, in `tone`.
    pub fn new(full: f32, segments: u8, tone: Tone) -> Self {
        Self { full: clamp01(full), segments, tone, mark: None, red_from: None }
    }

    /// A store, better full (armour, propellant, energy): amber under half, red under a quarter.
    pub fn store(full: f32, segments: u8) -> Self {
        let tone = if full < 0.25 {
            Tone::Red
        } else if full < 0.5 {
            Tone::Amber
        } else {
            Tone::Cyan
        };
        Self::new(full, segments, tone)
    }

    /// A load, worse full (heat, strain, the blows' impact): amber over 60%, red over 85%.
    pub fn load(full: f32, segments: u8) -> Self {
        let tone = if full > 0.85 {
            Tone::Red
        } else if full > 0.6 {
            Tone::Amber
        } else {
            Tone::Cyan
        };
        Self::new(full, segments, tone)
    }

    /// The speed dial: round to boost's cruise (`top`), marked at flight assist's (`cruise`).
    /// Faster (flight assist off, a fall) it stays full; the number says how fast.
    pub fn speed(speed: f32, cruise: f32, top: f32) -> Self {
        let top = top.max(1.0);
        Self { mark: Some(clamp01(cruise / top)), ..Self::new(speed / top, DIAL_SEGMENTS, Tone::Cyan) }
    }

    /// The G dial: round to half again what the pilot bears (`tolerance`), marked there and red past
    /// it; amber while flight assist holds them under it (`limited`), red over it.
    pub fn g(g: f32, tolerance: f32, limited: bool) -> Self {
        let top = (tolerance * G_HEADROOM).max(1.0);
        let tone = if g > tolerance {
            Tone::Red
        } else if limited {
            Tone::Amber
        } else {
            Tone::Cyan
        };
        let at = clamp01(tolerance / top);
        Self { mark: Some(at), red_from: Some(at), ..Self::new(g / top, DIAL_SEGMENTS, tone) }
    }

    /// How many of its segments are lit (rounded, so a full tank's last drop doesn't darken one).
    pub fn lit(&self) -> u8 {
        (self.full * f32::from(self.segments)).round().clamp(0.0, f32::from(self.segments)) as u8
    }
}

/// The dials' segments, round their ring.
pub const DIAL_SEGMENTS: u8 = 24;
/// The G dial reads to this many times the pilot's tolerance.
pub const G_HEADROOM: f32 = 1.5;

/// A dial: its ring, the number in it and the unit under that.
#[derive(Clone, Debug, PartialEq)]
pub struct Dial {
    pub gauge: Gauge,
    pub number: String,
    pub unit: String,
    pub unit_tone: Tone,
}

/// A row of a panel's table: what to press, what it is, its bar, its number, its state. Any can be
/// empty (a part's armour has no key, a beam saber no rounds).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub key: &'static str,
    pub label: String,
    pub label_tone: Tone,
    pub gauge: Option<Gauge>,
    pub value: String,
    pub value_tone: Tone,
    pub state: String,
    pub state_tone: Tone,
}

impl Row {
    /// A gauge's row: `label`, the bar, the number.
    pub fn meter(label: impl Into<String>, gauge: Gauge, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            label_tone: Tone::Label,
            value_tone: gauge.tone.plain_unless_warning(),
            gauge: Some(gauge),
            value: value.into(),
            ..Self::default()
        }
    }

    /// With a state after the number.
    pub fn with_state(mut self, state: impl Into<String>, tone: Tone) -> Self {
        self.state = state.into();
        self.state_tone = tone;
        self
    }
}

impl Tone {
    /// A gauge's number in plain white unless the gauge warns.
    fn plain_unless_warning(self) -> Tone {
        match self {
            Tone::Amber | Tone::Red => self,
            _ => Tone::Plain,
        }
    }
}

/// One panel's reading.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// The word on the right of its heading.
    pub title: String,
    pub title_tone: Tone,
    pub dials: Vec<Dial>,
    pub rows: Vec<Row>,
    pub notes: String,
    pub notes_tone: Tone,
}

/// Every panel's reading (the Orrery's is text alone, and stays the HUD's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readings {
    pub flight: Reading,
    pub suit: Reading,
    pub arms: Reading,
    pub hold: Reading,
    /// Each part's armour, for the suit's silhouette (`bc_proto::Part`'s order).
    pub parts: [f32; 6],
    /// In a fight, or just out of one ([`Fight`]): what it needs is up; else the HUD is quiet.
    pub fight: bool,
    /// The suit the HUD's focus is on (`tags`).
    pub target: Option<Target>,
    /// What to do next, and how far off it is.
    pub goal: Goal,
    /// What to press here, now (the dock's way in): its key, and what it does.
    pub prompt: Option<(&'static str, String)>,
    /// The law here, while it matters ([`reach_heading`], near its line or past it).
    pub law: Option<(String, Tone)>,
    /// What the Orrery makes of it, in a line.
    pub orrery: String,
}

/// The suit the HUD's focus is on: its name, its torso's armour (it's lost with it) and how far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    pub name: String,
    pub armour: f32,
    pub range: String,
    /// What's going on with it: a lock on it, how it closes, its balance.
    pub said: String,
}

/// The objective: what, how far, and how (said for a while when it changes).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Goal {
    pub title: String,
    pub far: String,
    pub how: String,
}

/// A row where there's only room for a column: a key and a word over a large number (or `RDY`) and
/// its bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column {
    pub key: &'static str,
    pub head: String,
    pub head_tone: Tone,
    pub big: String,
    pub big_tone: Tone,
    pub gauge: Option<Gauge>,
}

/// The most columns drawn (three mounts, the special, the lock, the hold and the credits), the most of the
/// suit's hurt parts, and of its gauges.
pub const COLUMNS: usize = 7;
pub const HURT: usize = 3;
pub const GAUGES: usize = 4;

/// A name in a word: a weapon's last (`MACHINE CANNON`: `CANNON`), a short one whole.
pub fn short_name(label: &str) -> &str {
    if label.ends_with(" IN HAND") {
        return "IN HAND";
    }
    if label.chars().count() <= 9 { label } else { label.rsplit(' ').next().unwrap_or(label) }
}

impl Column {
    /// A row as a column: its number large, or its state if that's a word; what holds it up (a state
    /// too long to be large, unless it doesn't matter now) in place of its name.
    pub fn of(row: &Row) -> Self {
        let ready = matches!(row.state.as_str(), "RDY" | "READY");
        let idle = row.state.is_empty() || row.state == "---";
        let word = row.state.chars().count() <= 6;
        let said = !ready && !idle && row.state_tone != Tone::Dim && !(word && row.value.is_empty());
        let (head, head_tone) = if said {
            (row.state.clone(), row.state_tone)
        } else {
            (short_name(&row.label).to_string(), Tone::Label)
        };
        let (big, big_tone) = if !row.value.is_empty() {
            (row.value.clone(), row.value_tone)
        } else if ready {
            ("RDY".to_string(), Tone::Plain)
        } else if word && !idle {
            (row.state.clone(), row.state_tone)
        } else if said && row.state_tone == Tone::Cyan {
            ("ON".to_string(), Tone::Plain)
        } else {
            ("--".to_string(), Tone::Dim)
        };
        Self { key: row.key, head, head_tone, big, big_tone, gauge: row.gauge }
    }
}

impl Readings {
    /// The weapons, the special and the lock as columns; `whole`, with the target after them in a fight,
    /// out of one the hold. (The Orrery has its own line.)
    pub fn columns(&self, whole: bool) -> Vec<Column> {
        let mut out: Vec<Column> =
            self.arms.rows.iter().filter(|r| r.label != "ORRERY").map(Column::of).collect();
        if whole {
            match self.target.as_ref().filter(|_| self.fight) {
                Some(t) => out.push(Column {
                    head: "TARGET".into(),
                    head_tone: Tone::Amber,
                    big: format!("{:.0}%", clamp01(t.armour) * 100.0),
                    big_tone: Tone::Amber,
                    gauge: Some(Gauge::new(t.armour, 12, Tone::Amber)),
                    ..Column::default()
                }),
                // (The credits once there's something to say of them: a bounty to be paid.)
                None => out.extend(
                    (self.hold.rows.iter().enumerate())
                        .filter(|(i, r)| *i == 0 || !r.state.is_empty())
                        .map(|(_, r)| Column::of(r)),
                ),
            }
        }
        out.truncate(COLUMNS);
        out
    }

    /// The suit's parts that aren't whole, the worst first.
    pub fn hurt(&self) -> Vec<Row> {
        let mut out: Vec<Row> =
            self.suit.rows.iter().filter(|r| r.gauge.is_some_and(|g| g.full < 0.995)).cloned().collect();
        out.sort_by(|a, b| full(a).total_cmp(&full(b)));
        out.truncate(HURT);
        out
    }

    /// The flight's gauges: the tank, the heat and the energy always, the rest once there's something
    /// in them.
    pub fn gauges(&self) -> Vec<Row> {
        let rows = self.flight.rows.iter().enumerate();
        rows.filter(|(i, r)| *i < 3 || full(r) > 0.05).map(|(_, r)| r.clone()).take(GAUGES).collect()
    }
}

fn full(r: &Row) -> f32 {
    r.gauge.map_or(0.0, |g| g.full)
}

/// Whether the pilot is in a fight, and for a while after: what a fight needs stays up between
/// one shot and the next.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fight {
    until: f64,
}

/// How long after its last blow a fight's over, s.
pub const CALM_AFTER: f64 = 6.0;
/// A hostile this near (m) makes it one.
pub const FIGHT_RANGE: f32 = 1_500.0;

impl Fight {
    /// At `now` (s), with something of a fight going on (`hot`) or not.
    pub fn step(&mut self, now: f64, hot: bool) -> bool {
        if hot {
            self.until = now + CALM_AFTER;
        }
        now < self.until
    }
}

/// Which way something is, `local` to the view (x right, y up, −z ahead), in a word.
pub fn bearing(local: glam::Vec3) -> &'static str {
    let a = local.abs();
    if a.z >= a.x && a.z >= a.y {
        if local.z < 0.0 { "AHEAD" } else { "BEHIND" }
    } else if a.x >= a.y {
        if local.x < 0.0 { "LEFT" } else { "RIGHT" }
    } else if local.y < 0.0 {
        "BELOW"
    } else {
        "ABOVE"
    }
}

/// The scales a screen's content is drawn at, and the steps between them.
pub const MIN_SCALE: f32 = 1.0;
pub const MAX_SCALE: f32 = 3.0;
const STEP: f32 = 0.1;
/// A panel grows only once it has this much more room, so a line coming and going doesn't make it
/// jitter.
const GROW: f32 = 0.15;

/// The scale a screen's content is drawn at: as large as it fits its `room` (px), in
/// tenths. Drawn at `scale`, it measured `size`; it shrinks as soon as it overflows, and grows only
/// once there's room for it to grow by more than a step.
pub fn fit(scale: f32, size: [f32; 2], room: [f32; 2]) -> f32 {
    if !(size[0] > 0.0 && size[1] > 0.0) {
        return scale;
    }
    let most = (room[0] / size[0]).min(room[1] / size[1]) * scale;
    let step = ((most / STEP + 1e-3).floor() * STEP).clamp(MIN_SCALE, MAX_SCALE);
    if step < scale - 1e-4 || step >= scale + GROW { step } else { scale }
}

fn clamp01(v: f32) -> f32 {
    if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) }
}

/// The suit panel's note for how fed the pilot is (the own state's `fed`): what it does to the G
/// they bear, under the real flight rules as the stim's line says it (`WELL FED +0.5G`). Fed and
/// peckish cost nothing, and say nothing; nor does a condition the wire doesn't know.
pub fn fed_note(fed: u8) -> Option<String> {
    use bc_sim::content::body::{Fed, fed_g};
    let f = Fed::from_index(fed)?;
    let g = fed_g(f);
    (g != 0.0).then(|| format!("{} {g:+}G", f.tag()))
}

/// Whether the pilot's condition (the own state's `fed`) costs them G: the suit panel's notes warn.
pub fn fed_warns(fed: u8) -> bool {
    use bc_sim::content::body::{Fed, fed_g};
    Fed::from_index(fed).is_some_and(|f| fed_g(f) < 0.0)
}

/// A holdup's words split at their middle dot: the cause (`OVERHEATED`), for the weapon's row, and
/// what to do about it (`let it cool`), for the notes.
pub fn cause_and_cure(words: &str) -> (&str, Option<&str>) {
    match words.split_once(" · ") {
        Some((cause, cure)) => (cause, Some(cure)),
        None => (words, None),
    }
}

/// The law in space under the sector's (`bc_sim::colony::reach`), for a pilot at
/// `pos`: which side of the colony's reach they're on, and how far the line is, with its tone.
/// Nothing under sides, where nowhere is different.
pub fn reach_heading(law: bc_sim::colony::reach::Law, pos: glam::Vec3) -> Option<(String, Tone)> {
    use bc_sim::colony::reach::{Law, past_line};
    if law != Law::OpenSpace {
        return None;
    }
    let past = past_line(pos);
    let km = past.abs() / 1_000.0;
    Some(if past > 0.0 {
        (format!("OPEN SPACE · PILOTS FAIR GAME · REACH {km:.1} KM"), Tone::Amber)
    } else {
        (format!("COLONY'S REACH · PILOTS SAFE · OPEN SPACE {km:.1} KM"), Tone::Dim)
    })
}

/// How near the reach's line (m) it's worth saying which side of it the pilot is on, inside it.
pub const NEAR_LINE: f32 = 1_500.0;

/// [`reach_heading`], while it matters: out in open space, or near enough the line to cross it.
pub fn law_here(law: bc_sim::colony::reach::Law, pos: glam::Vec3) -> Option<(String, Tone)> {
    let past = bc_sim::colony::reach::past_line(pos);
    reach_heading(law, pos).filter(|_| past > -NEAR_LINE)
}

/// What the pilot is told crossing the colony's reach's line (`open`: out into open space).
pub fn reach_crossed(open: bool) -> &'static str {
    if open {
        "OPEN SPACE · PAST THE COLONY'S REACH ANY PILOT CAN FIRE ON YOU, AND YOU ON THEM"
    } else {
        "THE COLONY'S REACH · NO PILOT'S FIRE LANDS HERE, NOR YOURS ON THEM · DRONES STILL DO"
    }
}

/// What the pilot is told when they fire on a pilot the colony's reach shelters (they're in it,
/// or the pilot under the reticle is): why the rounds will pass them by.
pub const SHELTERED: &str = "NO HARM · THE COLONY'S REACH SHELTERS PILOTS · FIGHT THEM IN OPEN SPACE";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reach_heading_says_which_side_of_the_line_and_how_far() {
        use bc_sim::colony::reach::{Law, REACH_M};
        use bc_sim::world::{COLONY_CENTER, COLONY_RADIUS};
        let off_hull = |m: f32| COLONY_CENTER - glam::Vec3::Z * (COLONY_RADIUS + m);
        assert_eq!(reach_heading(Law::Sides, off_hull(9_000.0)), None, "sides: nothing to say");
        let (out, tone) = reach_heading(Law::OpenSpace, off_hull(REACH_M + 1_200.0)).unwrap();
        assert_eq!(out, "OPEN SPACE · PILOTS FAIR GAME · REACH 1.2 KM");
        assert_eq!(tone, Tone::Amber);
        let (inside, tone) = reach_heading(Law::OpenSpace, off_hull(REACH_M - 800.0)).unwrap();
        assert_eq!(inside, "COLONY'S REACH · PILOTS SAFE · OPEN SPACE 0.8 KM");
        assert_eq!(tone, Tone::Dim);
        // Said while it matters: out there, or near the line.
        assert!(law_here(Law::OpenSpace, off_hull(REACH_M + 9_000.0)).is_some());
        assert!(law_here(Law::OpenSpace, off_hull(REACH_M - 800.0)).is_some());
        assert_eq!(law_here(Law::OpenSpace, off_hull(REACH_M - NEAR_LINE - 100.0)), None);
        assert!(reach_crossed(true).starts_with("OPEN SPACE"));
        assert!(reach_crossed(false).starts_with("THE COLONY'S REACH"));
    }

    #[test]
    fn the_condition_says_what_it_does_to_the_g() {
        use bc_sim::content::body::Fed;
        assert_eq!(fed_note(Fed::WellFed as u8).as_deref(), Some("WELL FED +0.5G"));
        assert_eq!(fed_note(Fed::Fed as u8), None);
        assert_eq!(fed_note(Fed::Peckish as u8), None);
        assert_eq!(fed_note(Fed::Hungry as u8).as_deref(), Some("HUNGRY -0.5G"));
        assert_eq!(fed_note(Fed::Starving as u8).as_deref(), Some("STARVING -1G"));
        assert_eq!(fed_note(5), None, "not a condition");
        assert!(fed_warns(Fed::Hungry as u8) && fed_warns(Fed::Starving as u8));
        assert!(!fed_warns(Fed::WellFed as u8) && !fed_warns(Fed::Peckish as u8) && !fed_warns(9));
    }

    #[test]
    fn stores_warn_empty_and_loads_warn_full() {
        assert_eq!(Gauge::store(1.0, 10).tone, Tone::Cyan);
        assert_eq!(Gauge::store(0.4, 10).tone, Tone::Amber);
        assert_eq!(Gauge::store(0.2, 10).tone, Tone::Red);
        assert_eq!(Gauge::load(0.1, 10).tone, Tone::Cyan);
        assert_eq!(Gauge::load(0.7, 10).tone, Tone::Amber);
        assert_eq!(Gauge::load(0.9, 10).tone, Tone::Red);
        // Its number is white unless it warns.
        assert_eq!(Row::meter("HEAT", Gauge::load(0.1, 10), "10%").value_tone, Tone::Plain);
        assert_eq!(Row::meter("HEAT", Gauge::load(0.9, 10), "90%").value_tone, Tone::Red);
    }

    #[test]
    fn segments_light_rounded_and_never_past_the_end() {
        assert_eq!(Gauge::store(1.0, 10).lit(), 10);
        assert_eq!(Gauge::store(0.96, 10).lit(), 10);
        assert_eq!(Gauge::store(0.04, 10).lit(), 0);
        assert_eq!(Gauge::store(0.55, 10).lit(), 6);
        assert_eq!(Gauge::new(7.0, 8, Tone::Cyan).lit(), 8);
        assert_eq!(Gauge::new(f32::NAN, 8, Tone::Cyan).lit(), 0);
    }

    #[test]
    fn the_dials_read_against_the_suit_and_the_pilot() {
        // Cruise is marked; boost's cruise fills it; faster stays full.
        let s = Gauge::speed(60.0, 60.0, 108.0);
        assert!((s.mark.unwrap() - 60.0 / 108.0).abs() < 1e-6);
        assert!((s.full - 60.0 / 108.0).abs() < 1e-6);
        assert_eq!(Gauge::speed(400.0, 60.0, 108.0).full, 1.0);
        // The tolerance is marked two thirds round, red past it; flight assist's hold is amber.
        let g = Gauge::g(3.0, 6.0, false);
        assert!((g.mark.unwrap() - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(g.red_from, g.mark);
        assert_eq!(g.tone, Tone::Cyan);
        assert_eq!(Gauge::g(5.97, 6.0, true).tone, Tone::Amber);
        assert_eq!(Gauge::g(7.0, 6.0, false).tone, Tone::Red);
    }

    #[test]
    fn what_a_screen_shows_fits_it_without_jitter() {
        // Half the room it has, at 1: twice as large.
        assert!((fit(1.0, [100.0, 50.0], [200.0, 400.0]) - 2.0).abs() < 1e-4);
        // A hair too large: a step smaller, and there it stays.
        let s = fit(2.0, [201.0, 100.0], [200.0, 400.0]);
        assert!((s - 1.9).abs() < 1e-4, "{s}");
        assert_eq!(fit(s, [201.0 * s / 2.0, 100.0 * s / 2.0], [200.0, 400.0]), s);
        // A line gone gives it a little room: not enough to grow by.
        assert_eq!(fit(2.0, [190.0, 100.0], [200.0, 400.0]), 2.0);
        // Much more room: it grows, as far as the largest scale.
        assert!((fit(2.0, [100.0, 50.0], [200.0, 400.0]) - 3.0).abs() < 1e-4);
        // Nothing measured yet: as it is.
        assert_eq!(fit(1.7, [0.0, 0.0], [200.0, 400.0]), 1.7);
    }

    fn row(label: &str, value: &str, state: &str, tone: Tone) -> Row {
        Row { label: label.into(), value: value.into(), ..Row::default() }.with_state(state, tone)
    }

    #[test]
    fn a_weapon_is_a_word_and_a_number() {
        let c = |r: Row| {
            let c = Column::of(&r);
            (c.head, c.head_tone, c.big, c.big_tone)
        };
        let (label, plain, dim) = (Tone::Label, Tone::Plain, Tone::Dim);
        // Ready: its rounds, or RDY.
        let got = c(row("MACHINE CANNON", "212", "RDY", Tone::Cyan));
        assert_eq!(got, ("CANNON".into(), label, "212".into(), plain));
        assert_eq!(c(row("BEAM RIFLE", "", "RDY", Tone::Cyan)), ("RIFLE".into(), label, "RDY".into(), plain));
        // Held up: what by, over its rounds.
        let got = c(row("BEAM RIFLE", "", "OVERHEATED", Tone::Amber));
        assert_eq!(got, ("OVERHEATED".into(), Tone::Amber, "--".into(), dim));
        let got = c(row("MACHINE CANNON", "0", "NO ROUNDS", Tone::Red));
        assert_eq!(got, ("NO ROUNDS".into(), Tone::Red, "0".into(), plain));
        // Between shots its name stays put.
        let got = c(row("BEAM RIFLE", "", "CYCLING 0.4 s", dim));
        assert_eq!(got, ("RIFLE".into(), label, "--".into(), dim));
        // A short state is the large word; a long one that's on, over ON.
        let got = c(row("BEAM RIFLE", "", "FULL", Tone::Amber));
        assert_eq!(got, ("RIFLE".into(), label, "FULL".into(), Tone::Amber));
        assert_eq!(c(row("WARDS", "", "RACKED", dim)), ("WARDS".into(), label, "RACKED".into(), dim));
        let got = c(row("ECLIPSE", "", "JAMMING", Tone::Cyan));
        assert_eq!(got, ("JAMMING".into(), Tone::Cyan, "ON".into(), plain));
        // A lock with nothing under it keeps its name.
        let got = c(row("LOCK", "--", "aim at a hostile", dim));
        assert_eq!(got, ("LOCK".into(), label, "--".into(), plain));
        assert_eq!(short_name("BEAM RIFLE IN HAND"), "IN HAND");
        assert_eq!(short_name("SUIT MODE"), "SUIT MODE");
    }

    #[test]
    fn the_target_takes_the_holds_place() {
        let mut r = Readings::default();
        r.arms.rows = vec![row("BEAM RIFLE", "", "RDY", Tone::Cyan), row("ORRERY", "", "STANDBY", Tone::Dim)];
        r.hold.rows = vec![
            Row::meter("HOLD", Gauge::new(0.2, 12, Tone::Cyan), "0.6/3.0 t"),
            row("CR", "20", "", Tone::Plain),
        ];
        let heads = |r: &Readings, whole| r.columns(whole).into_iter().map(|c| c.head).collect::<Vec<_>>();
        assert_eq!(heads(&r, true), ["RIFLE", "HOLD"]);
        r.hold.rows[1] = row("CR", "20", "+250 BOUNTY", Tone::Green);
        assert_eq!(heads(&r, true), ["RIFLE", "HOLD", "+250 BOUNTY"]);
        assert_eq!(heads(&r, false), ["RIFLE"]);
        r.target =
            Some(Target { name: "ARGO".into(), armour: 0.38, range: "60 m".into(), ..Target::default() });
        assert_eq!(heads(&r, true), ["RIFLE", "HOLD", "+250 BOUNTY"], "out of a fight it can wait");
        r.fight = true;
        assert_eq!(heads(&r, true), ["RIFLE", "TARGET"]);
        assert_eq!(r.columns(true)[1].big, "38%");
    }

    #[test]
    fn only_what_matters_of_the_suit_is_said() {
        let mut r = Readings::default();
        let part = |n: &str, f| Row::meter(n, Gauge::store(f, 10), "");
        r.suit.rows = vec![
            part("HEAD", 0.9),
            part("TORSO", 1.0),
            part("L-ARM", 0.2),
            part("LEGS", 0.6),
            part("PACK", 0.95),
        ];
        let hurt: Vec<_> = r.hurt().into_iter().map(|r| r.label).collect();
        assert_eq!(hurt, ["L-ARM", "LEGS", "HEAD"], "the worst first, the whole not at all");
        let load = |n: &str, f| Row::meter(n, Gauge::load(f, 20), "");
        r.flight.rows = vec![
            load("BOOST", 0.0),
            load("HEAT", 0.0),
            load("ENERGY", 0.0),
            load("BALANCE", 0.0),
            load("STRAIN", 0.4),
        ];
        let gauges: Vec<_> = r.gauges().into_iter().map(|r| r.label).collect();
        assert_eq!(gauges, ["BOOST", "HEAT", "ENERGY", "STRAIN"]);
    }

    #[test]
    fn a_fight_lingers_after_its_last_blow() {
        let mut f = Fight::default();
        assert!(!f.step(10.0, false));
        assert!(f.step(11.0, true) && f.step(11.0 + CALM_AFTER - 0.1, false));
        assert!(!f.step(11.0 + CALM_AFTER, false));
    }

    #[test]
    fn a_threat_is_somewhere() {
        use glam::Vec3;
        assert_eq!(bearing(Vec3::new(1.0, 2.0, -9.0)), "AHEAD");
        assert_eq!(bearing(Vec3::new(1.0, 2.0, 9.0)), "BEHIND");
        assert_eq!(bearing(Vec3::new(-5.0, 2.0, 1.0)), "LEFT");
        assert_eq!(bearing(Vec3::new(5.0, 2.0, 1.0)), "RIGHT");
        assert_eq!(bearing(Vec3::new(1.0, -5.0, 1.0)), "BELOW");
        assert_eq!(bearing(Vec3::new(1.0, 5.0, 1.0)), "ABOVE");
    }

    #[test]
    fn holdups_split_into_cause_and_cure() {
        assert_eq!(cause_and_cure("OVERHEATED · let it cool"), ("OVERHEATED", Some("let it cool")));
        assert_eq!(cause_and_cure("ARM LOST"), ("ARM LOST", None));
    }
}
