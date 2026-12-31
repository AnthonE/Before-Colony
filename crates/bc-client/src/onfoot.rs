//! On foot in the hangar bay (survival rules): the pilot's body and eyes, what they can reach and
//! use, and the sequences between the bay and space.
//!
//! - The pilot walks the bay's layout (`bc_client_core::walker`): W A S D, Shift to run, Space to
//!   jump; the mouse looks. What's in view and in reach can be used with E: a terminal opens its
//!   panel on the page, the airlock the menu (the way out of the bay is through it), and the
//!   cockpit boards the suit and launches it.
//! - Launching: the pilot climbs in and flight control is asked; the bay vents, its doors open
//!   and the catapult throws the suit down the launch tunnel into space, where the flight camera
//!   (chasing, or the cockpit) picks it up.
//! - Coming home (Enter, at rest inside the dock's ring of lights): the suit glides in down the
//!   tunnel, the doors shut behind it and the pilot climbs out onto the catwalk. After a suit is
//!   lost the pilot comes back in through the airlock, to an empty gantry.
//! - The airlock leads out onto Bay Row, the base's deck (E), and down a spoke's lift to the ring's
//!   town (Q), where a new pilot wakes: its streets, its cars, and the lifts back up.
//!
//! The server knows none of this: only where the pilot is (`core.hangar.place`) and what they ask
//! for. Space skips a sequence.

use bc_client_core::base as deck_foot;
use bc_client_core::bay::{CATWALK_Y, HATCH, Layout, Refit, SPAWN, SUIT_AT, Spot};
use bc_client_core::brawl::{self, Use};
use bc_client_core::dock;
use bc_client_core::town as town_foot;
use bc_client_core::traffic::{InTheWay, Traffic};
use bc_client_core::vehicle::{Drive, Vehicle};
use bc_client_core::walker::{Guide, Stride, Walker};
use bc_client_core::watch::{self, Offence, Pursuit};
use bc_econ::item::thousands;
use bc_econ::wire::{Outcome, Place, Request};
use bc_econ::{Bay, Suit};
use bc_model::rig::Bone;
use bc_proto::Part;
use bc_proto::presence::PersonPose;
use bc_sim::colony::deck::{BASE, DeckPos, RING, local_frame as deck_frame};
use bc_sim::colony::street;
use bc_sim::content::{Kit, Kits};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;

use crate::base::BaseView;
use crate::camera::MainCamera;
use crate::dev_hooks::DevStatus;
use crate::hangar::{BAY_ORIGIN, BayState, DOOR_SECS, Indoors};
use crate::net::{GameClient, NetState, now_s};
use crate::page::{Panel, Ui, UiCmd, UiCmds};
use crate::pointer::PointerRes;
use crate::settings::SettingsRes;
use crate::terminal::TerminalLog;
use crate::town::{TownAt, TownCars, TownView};
use crate::view::ViewPrefs;

const SENSITIVITY: f32 = 0.0022;
/// Climbing into the cockpit, s (then the screen waits, dark, on flight control).
const BOARD_SECS: f32 = 1.0;
/// How long flight control has to answer, s.
const ANSWER_SECS: f32 = 8.0;
/// The bay vents and its doors open, s.
const VENT_SECS: f32 = DOOR_SECS + 1.3;
/// The klaxon sounds this long before the doors move, s.
const KLAXON_SECS: f32 = 0.8;
/// The catapult's run down the tunnel, s, and how hard it throws, m/s².
const CATAPULT_SECS: f32 = 3.2;
const CATAPULT_ACCEL: f32 = 49.0;
/// The suit lets go of its bay's cradle this long before the catapult's throw ends on screen (the
/// round trip to the server, so it's out of the door as the view cuts to it).
const RELEASE_LEAD: f32 = 0.35;
/// A homecoming: the suit glides in from this far down the tunnel, m, taking this long, s; the
/// doors start to close once it's through; the pilot climbs out at the end.
const ARRIVE_FROM: f32 = 170.0;
const GLIDE_SECS: f32 = 4.2;
const ARRIVE_SECS: f32 = 7.0;
/// Coming in through the airlock, s.
const ENTER_SECS: f32 = 1.6;
/// The screen fades back in over this long, s.
const REVEAL_SECS: f32 = 0.5;
/// How much walking a slow frame catches up, s. The pilot's own legs: a second's worth (no further,
/// blind, after a hitch). A guide's (the dev hooks' errands, the autopilot's): more, so its walk
/// across the town keeps to the clock on a page drawing it in software at a few seconds a frame
/// (held to a second a frame, a walk took several times as long).
const OWN_CATCH_UP: f32 = 1.0;
const GUIDE_CATCH_UP: f32 = 4.0;

/// Where the pilot is in the bay's sequences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seq {
    /// On their own feet (or flying: nothing going on).
    #[default]
    Walking,
    /// Climbing into the cockpit, waiting on flight control.
    Boarding,
    /// The bay vents and its doors open.
    Venting,
    /// The catapult throws the suit down the tunnel.
    Catapult,
    /// Home: the suit glides in and the doors close behind it.
    Arriving,
    /// Coming in through the airlock.
    Entering,
}

impl Seq {
    pub fn name(self) -> &'static str {
        match self {
            Seq::Walking => "walking",
            Seq::Boarding => "boarding",
            Seq::Venting => "venting",
            Seq::Catapult => "catapult",
            Seq::Arriving => "arriving",
            Seq::Entering => "entering",
        }
    }

    /// The view is in the bay while this goes on, wherever the pilot is.
    fn indoors(self) -> bool {
        self != Seq::Walking
    }

    fn skippable(self) -> bool {
        matches!(self, Seq::Venting | Seq::Catapult | Seq::Arriving)
    }
}

/// On foot on the base's deck in the hub (`bc_client_core::base`, `docs/RING.md`): the pilot's body
/// in the deck's frame (`(x, h, −s)`), the bay whose airlock they came out of, where they're being
/// walked to, and whether they're at their airlock's door.
#[derive(Clone, Debug)]
pub struct DeckFoot {
    pub walker: Walker,
    pub bay: u8,
    guide: Option<Guide>,
    pub at_door: bool,
}

impl DeckFoot {
    /// Just out of bay `bay`'s airlock onto Bay Row.
    fn out(bay: u8) -> Self {
        Self { walker: deck_foot::out_of_the_airlock(bay), bay, guide: None, at_door: false }
    }

    /// Where on the deck they stand.
    pub fn feet(&self) -> DeckPos {
        DeckPos::from_walker(BASE, self.walker.feet)
    }

    /// The eye, where it looks and which way is up, in the colony's own frame.
    fn view(&self) -> (Vec3, Vec3, Vec3) {
        let at = DeckPos::from_walker(BASE, self.walker.eye());
        let turn = deck_frame(BASE, at.s);
        (at.to_colony(), turn * self.walker.look(), turn * Vec3::Y)
    }
}

/// On foot or at the wheel in the ring's town (`bc_client_core::town`, `docs/FREE_ROAM.md`): the
/// pilot's body in the ring's deck's frame (`(x, h, −s)`), where they're being walked to, the lift
/// whose door they could use, a car at hand, and the car they drive.
#[derive(Clone, Debug)]
pub struct TownFoot {
    pub walker: Walker,
    guide: Option<Guide>,
    pub lift: Option<u16>,
    /// A car at hand to take: where it stands, and which of the ones they left it is (if one).
    pub car: Option<(Vehicle, Option<usize>)>,
    pub drive: Option<Vehicle>,
    /// The chase camera's heading behind the car, rad, and the eye's own turn off it (round, up).
    cam_yaw: f32,
    orbit: Vec2,
    /// Looking out from the driver's seat (Tab), not from behind the car.
    seat_view: bool,
    /// The district they were last in (its name is said on the way into the next).
    district: Option<u16>,
    /// Told what the Watch's heat means (the first time it rises).
    told_watch: bool,
    /// The town's traffic as this client has it: held back by what's in its lanes.
    traffic: Traffic,
    /// A car of the traffic stopped at the pilot's hand, for the taking.
    jack: Option<bc_client_core::traffic::Shown>,
    /// The cars near them: what their car and their legs run into.
    cars: town_foot::Obstacles,
    /// How much the Watch wants them (the server's word, `Update::Heat`), as last drawn, and its
    /// units near them, the server's (`bc_client_core::watch`).
    pub heat: u8,
    pub pursuit: Pursuit,
    /// The town's people out of its crowd round them, the server's (`bc_client_core::crowd`).
    pub loose: bc_client_core::crowd::Loose,
    /// The highest level a word of the Watch's has already explained (`Update::Watched`), and
    /// the last offence said without a rise, and when (so a run of knocks isn't said each time).
    said_heat: u8,
    said_at: Option<(Offence, f64)>,
    /// How long till a knock is reported again, s.
    knock_wait: f32,
    /// The people their own car has knocked down, till the server's word has them
    /// (`Update::Street`).
    struck: Vec<bc_econ::wire::Down>,
    /// Someone in a lift's square their stopped car could take as a fare; and whether the fare
    /// they carry is where they asked to be set down.
    pub hail: Option<street::Rider>,
    /// Everybody hailing a ride by the lifts round them, the nearest first, each with how far off.
    pub hailing: Vec<(street::Rider, f32)>,
    pub fare_there: bool,
    /// Q at a lift's door rides across the hub to the square this many lifts on round the ring
    /// (R picks another).
    across: u16,
    /// What their own hands have taken out of the town's crowd and left about that the server's
    /// word (`Update::Street`) may not have yet; the server's id of each car left about as
    /// `TownCars::left` has them (0: their own, not the server's yet); and where the car they hold
    /// came from (`id`, `by` and its place unused till it's left).
    mine: bc_client_core::taken::Mine,
    left_ids: Vec<u32>,
    held: Option<bc_econ::wire::LeftCar>,
    /// The other pilots their car ran down lately, and when (the server's asked once each).
    ran: Vec<(u16, f64)>,
}

/// The chase camera behind a car in the town: how far back and up it sits, m, and how fast its
/// heading comes round to the car's (1/s).
const TOWN_CHASE: (f32, f32) = (7.5, 2.7);
const TOWN_CHASE_TURN: f32 = 3.5;
/// Into another car at more than this is a crash its driver calls in, m/s; under it, a scrape.
const KNOCK: f32 = 9.0;
/// A driver gets out only this slow, m/s.
const TOWN_GET_OUT: f32 = 4.0;
/// How far round a pilot the town's traffic minds what's in its lanes, m (`traffic::Traffic`).
const TOWN_TRAFFIC: f32 = 230.0;

impl TownFoot {
    /// Just out of lift `k`'s door.
    fn out(k: u16) -> Self {
        Self::at(town_foot::out_of_the_lift(k))
    }

    /// Standing where `walker` stands: woken where they left the town (`town_foot::woken`).
    fn at(walker: Walker) -> Self {
        Self {
            walker,
            guide: None,
            lift: None,
            car: None,
            drive: None,
            cam_yaw: 0.0,
            orbit: Vec2::ZERO,
            seat_view: false,
            district: None,
            told_watch: false,
            traffic: Traffic::default(),
            jack: None,
            cars: town_foot::Obstacles::default(),
            heat: 0,
            pursuit: Pursuit::default(),
            loose: Default::default(),
            said_heat: 0,
            said_at: None,
            knock_wait: 0.0,
            struck: Vec::new(),
            hail: None,
            hailing: Vec::new(),
            fare_there: false,
            across: 1,
            mine: Default::default(),
            left_ids: Vec::new(),
            held: None,
            ran: Vec::new(),
        }
    }

    /// Where on the ring's floor they are: their feet, or their car.
    pub fn feet(&self) -> DeckPos {
        match &self.drive {
            Some(v) => DeckPos::new(RING, v.x, v.s, 0.0).wrapped(),
            None => town_foot::feet(&self.walker),
        }
    }

    /// The eye and where it looks, in the frame the town is drawn in (upright where they are,
    /// `town::TownAt`: +x across the ring, +y up, −z the way `s` grows).
    fn view(&self) -> (Vec3, Vec3) {
        let Some(v) = &self.drive else {
            return (
                Vec3::new(self.walker.feet.x, self.walker.feet.y + bc_sim::foot::EYE, 0.0),
                self.walker.look(),
            );
        };
        let heading = |yaw: f32| Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let car = Vec3::new(v.x, 0.0, 0.0);
        if self.seat_view {
            let yaw = v.yaw + self.orbit.x;
            let look = (heading(yaw) * self.orbit.y.cos() + Vec3::Y * self.orbit.y.sin()).normalize();
            return (car + Vec3::Y * v.spec().eye + heading(v.yaw) * 0.2, look);
        }
        let back = heading(self.cam_yaw + self.orbit.x);
        let pitch = (0.3 - self.orbit.y).clamp(0.05, 1.2);
        let target = car + Vec3::Y * 1.3;
        let boom =
            (-back * pitch.cos() + Vec3::Y * pitch.sin()) * TOWN_CHASE.0 + Vec3::Y * (TOWN_CHASE.1 - 2.2);
        // Pulled in ahead of anything between the car and the eye.
        let mut reach = 1.0;
        for k in 1..=8 {
            let u = k as f32 / 8.0;
            let p = target + boom * u;
            let w = Vec3::new(p.x, p.y, p.z - v.s);
            if bc_sim::colony::deck::solid(RING, w - Vec3::splat(0.35), w + Vec3::splat(0.35)) {
                reach = (u - 0.15).max(0.12);
                break;
            }
        }
        let eye = target + boom * reach;
        (eye, (target + back * 3.0 - eye).normalize())
    }

    /// One frame at the wheel: the car driven on, kept in the ring's round, and the camera brought
    /// round behind it. True if it knocked another car hard.
    fn drive_on(&mut self, d: &Drive, look: Vec2, dt: f32, cam_dt: f32) -> bool {
        let Some(v) = self.drive.as_mut() else { return false };
        let mut left = dt;
        let mut knocked = false;
        while left > 1e-4 {
            let h = left.min(0.05);
            left -= h;
            let speed = v.speed.abs();
            knocked |= town_foot::drive(v, d, h, &self.cars) && speed > KNOCK;
        }
        v.s = DeckPos::new(RING, v.x, v.s, 0.0).wrapped().s;
        // The eye's own turn, eased back behind the car while it's moving.
        self.orbit.x -= look.x;
        self.orbit.y = (self.orbit.y - look.y).clamp(-0.9, 0.5);
        if v.speed.abs() > 2.0 && look == Vec2::ZERO {
            self.orbit *= (-1.2 * cam_dt).exp();
        }
        let off = (v.yaw - self.cam_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        self.cam_yaw += off * (1.0 - (-TOWN_CHASE_TURN * cam_dt).exp());
        knocked
    }

    /// Into `car`'s seat.
    fn take(&mut self, car: Vehicle) {
        self.cam_yaw = car.yaw;
        self.orbit = Vec2::ZERO;
        self.drive = Some(car);
        self.guide = None;
        self.car = None;
    }

    /// Out of the car, beside it, facing the way it does: the car, to leave where it stands.
    fn get_out(&mut self) -> Option<Vehicle> {
        let v = self.drive.take()?;
        let (x, s) = v.door_spot();
        let (fx, fs) = v.forward();
        self.walker = Walker::at(DeckPos::new(RING, x, s, 0.0).walker(), Vec3::new(fx, 0.0, -fs));
        self.walker.grounded = true;
        Some(Vehicle { speed: 0.0, wheel: 0.0, ..v })
    }
}

/// The pilot on foot.
#[derive(Resource)]
pub struct OnFoot {
    layout: Layout,
    pub walker: Walker,
    /// Walking the pilot somewhere (a dev hook, or the autopilot).
    guide: Option<Guide>,
    /// What the pilot could use, where they stand and look.
    pub focus: Option<Spot>,
    pub seq: Seq,
    /// When the sequence began (the page's clock, s).
    since: f64,
    /// Where the pilot was, as last seen.
    place: Option<Place>,
    /// How the last sortie ended: it decides how the pilot comes home.
    outcome: Option<Outcome>,
    /// The suit being launched (the bay says it's out as soon as it is).
    launching: Option<Suit>,
    /// The eye and where it looked when boarding began (the camera eases away from them).
    from: (Vec3, Vec3),
    /// The screen fades in from black from this moment.
    reveal: Option<f64>,
    /// The airlock's door stands open until then.
    airlock_until: f64,
    /// On foot on the base's deck, out of the airlock.
    pub deck: Option<DeckFoot>,
    /// In the ring's town, down a spoke's lift.
    pub town: Option<TownFoot>,
    /// The town's lifts ridden so far: down a spoke from the bay, across the hub, back up (a wake
    /// where they left the town is no ride). The sound of each (`audio.rs`).
    rides: u32,
    /// A fight on foot, anywhere on foot (`bc_client_core::brawl`).
    pub brawl: Brawling,
}

/// A fight on foot as this screen keeps it (the server judges, `Request::Strike`, `RunDown`, `Help`):
/// the next blow's time, who a blow or E would reach, helping somebody up, and being down.
#[derive(Default)]
pub struct Brawling {
    /// When the next blow may be thrown, and till when this one's swing plays (the page's clock, s).
    ready: f64,
    swing: f64,
    /// Who a blow now would land on (`brawl::target`), and who's down that E would help up
    /// (`brawl::down_near`): each by the plaza's id.
    pub target: Option<u16>,
    pub help: Option<u16>,
    /// Lifting that pilot up since then, and whether the dev hook's use began it (it holds till
    /// they're up; E is held).
    helping: Option<(u16, f64, bool)>,
    /// Since when the pilot's been down, as this screen saw it fall (the view eases down to the
    /// ground), and when the server's word of the time left was heard.
    pub down_since: Option<f64>,
    down_heard: (u64, f64),
}

/// A blow is thrown at most once in this, s: the server's `bc_sim::colony::brawl::COOL_TICKS` and a
/// tenth (it counts whole ticks between blows as each is heard, and the wire's jitter shortens
/// one gap as often as it lengthens another: a blow mashed on its very edge would be refused, its
/// swing played for nothing). Its swing plays this long.
const BLOW_COOL: f64 = bc_sim::colony::brawl::COOL_TICKS as f64 / bc_sim::TICK_HZ as f64 + 0.1;
const SWING: f64 = 0.3;
/// Lying down: the eye this near the ground, m, rolled this far, rad, easing down over this long, s
/// (Gates' wounded view).
const DOWN_EYE: f32 = 0.45;
const DOWN_ROLL: f32 = 0.22;
const DOWN_DROP: f32 = 0.45;

impl Default for OnFoot {
    fn default() -> Self {
        let layout = Layout::new();
        Self {
            layout,
            walker: Self::at_the_airlock(),
            guide: None,
            focus: None,
            seq: Seq::Walking,
            since: 0.0,
            place: None,
            outcome: None,
            launching: None,
            from: (Vec3::ZERO, Vec3::Z),
            reveal: None,
            airlock_until: 0.0,
            deck: None,
            town: None,
            rides: 0,
            brawl: Brawling::default(),
        }
    }
}

impl OnFoot {
    /// Just in from the airlock, looking at the suit.
    fn at_the_airlock() -> Walker {
        Walker::at(SPAWN, (SUIT_AT - SPAWN).with_y(0.0).normalize())
    }

    fn start(&mut self, seq: Seq, now: f64) {
        self.seq = seq;
        self.since = now;
        self.guide = None;
    }

    /// Out of the sequence, on foot or flying, the screen fading back in.
    fn done(&mut self, now: f64) {
        self.seq = Seq::Walking;
        self.reveal = Some(now);
        self.launching = None;
    }

    fn enter(&mut self, now: f64) {
        self.walker = Self::at_the_airlock();
        self.start(Seq::Entering, now);
        self.airlock_until = now + f64::from(ENTER_SECS) * 0.5;
    }

    /// Out of the cockpit onto the catwalk, turned towards the stairs down.
    fn climb_out(&mut self) {
        self.walker = Walker::at(Vec3::new(0.8, CATWALK_Y, 1.9), -Vec3::X);
    }

    /// Until when the airlock's door stands open (it opens when the pilot comes in or leaves).
    pub fn airlock_until(&self) -> f64 {
        self.airlock_until
    }

    /// The town's lifts ridden so far (each ride one more).
    pub fn rides(&self) -> u32 {
        self.rides
    }

    /// The pilot's feet, if they're walking on them (not in a sequence or at a wheel): where they
    /// are, in the frame the walker walks in (the bay's, the deck's: continuous while they walk), and whether they're on the ground.
    pub fn feet_down(&self) -> Option<(Vec3, bool)> {
        if self.seq != Seq::Walking {
            return None;
        }
        let w = match self.place {
            Some(Place::Hangar) => &self.walker,
            Some(Place::Base) => &self.deck.as_ref()?.walker,
            Some(Place::Town) => &self.town.as_ref().filter(|t| t.drive.is_none())?.walker,
            _ => return None,
        };
        Some((w.feet, w.grounded))
    }

    fn t(&self, now: f64) -> f32 {
        (now - self.since) as f32
    }

    /// Where the suit is in a sequence, from its place in the gantry, and how fast it's going.
    fn suit_motion(&self, now: f64) -> (Vec3, Vec3) {
        let t = self.t(now);
        match self.seq {
            Seq::Catapult => (Vec3::Z * (-0.5 * CATAPULT_ACCEL * t * t), Vec3::Z * (-CATAPULT_ACCEL * t)),
            Seq::Arriving => {
                // Easing out: the retros burn it down to rest in the gantry.
                let u = (t / GLIDE_SECS).clamp(0.0, 1.0);
                let left = (1.0 - u).powi(3);
                let speed = 3.0 * (1.0 - u).powi(2) * ARRIVE_FROM / GLIDE_SECS;
                (Vec3::Z * (-ARRIVE_FROM * left), Vec3::Z * speed)
            }
            _ => (Vec3::ZERO, Vec3::ZERO),
        }
    }

    /// The camera, in the bay's frame: where it is, and what it looks at.
    fn view(&self, now: f64) -> (Vec3, Vec3) {
        let t = self.t(now);
        let eye = self.walker.eye();
        let first_person = (eye, eye + self.walker.look());
        // The whole bay from its back corner, the suit below and the doors beyond, pushing in.
        let corner = |t: f32| {
            (Vec3::new(12.5, 21.0, 22.0) - Vec3::new(0.35, 0.2, 0.6) * t, Vec3::new(-1.5, 7.0, -14.0))
        };
        let (offset, _) = self.suit_motion(now);
        let suit = SUIT_AT + offset;
        match self.seq {
            Seq::Walking | Seq::Entering => first_person,
            Seq::Boarding => {
                let u = smoothstep(0.0, BOARD_SECS, t);
                let (from, look) = self.from;
                let to = HATCH + Vec3::new(0.0, 0.2, 0.6);
                (from.lerp(to, u), (from + look).lerp(to + Vec3::Z, u))
            }
            Seq::Venting => corner(t),
            Seq::Catapult => {
                // From the corner to chasing it down the tunnel.
                let u = smoothstep(0.0, 1.0, t);
                let chase = (suit + Vec3::new(2.5, 5.5, 17.0), suit + Vec3::new(0.0, 3.0, -30.0));
                let (eye, at) = corner(VENT_SECS);
                (eye.lerp(chase.0, u), at.lerp(chase.1, u))
            }
            // By the exchange terminal, watching it come in through the doors.
            Seq::Arriving => (Vec3::new(-13.5, 2.5, -21.0), suit + Vec3::Y * 4.0),
        }
    }

    /// How dark the screen is, 0..1.
    fn curtain(&self, now: f64) -> f32 {
        let t = self.t(now);
        let dark = match self.seq {
            Seq::Walking => 0.0,
            Seq::Boarding => smoothstep(BOARD_SECS * 0.55, BOARD_SECS, t),
            Seq::Venting => 1.0 - smoothstep(0.0, REVEAL_SECS, t),
            Seq::Catapult => smoothstep(CATAPULT_SECS - 0.35, CATAPULT_SECS, t),
            Seq::Arriving => smoothstep(ARRIVE_SECS - 0.7, ARRIVE_SECS, t),
            Seq::Entering => 1.0 - smoothstep(0.0, ENTER_SECS * 0.6, t),
        };
        let reveal = self.reveal.map_or(0.0, |at| 1.0 - smoothstep(0.0, REVEAL_SECS, (now - at) as f32));
        dark.max(reveal)
    }
}

fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A full-screen black veil over the game (and under the page) for the sequences' cuts.
#[derive(Component)]
pub struct Curtain;

pub fn setup_onfoot(mut commands: Commands) {
    commands.spawn((
        Curtain,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::NONE),
        GlobalZIndex(100),
    ));
}

/// Sends a request to the hangar.
fn ask(net: &NetState, game: &crate::net::Game, req: &Request) {
    if let Some(t) = net.get() {
        t.send_control(game.core.request(req));
    }
}

/// A car the pilot holds in the town, as it'll be left: where it came from (a kerb, or the traffic),
/// the rest filled in when it is.
fn left_from(kerb: Option<u32>, car: Option<u32>) -> bc_econ::wire::LeftCar {
    bc_econ::wire::LeftCar { id: 0, x: 0.0, s: 0.0, yaw: 0.0, kerb, car, by: 0, at: 0 }
}

/// A car left about in the town as this client draws it: where it stands and its look's seed (the
/// kerb's car's it came from, or the traffic's car's), and, out of the traffic, its seed and what it
/// was (`TownCars::jacked`: it keeps the look it had there).
fn left_car(c: &bc_econ::wire::LeftCar) -> ((Vehicle, u32), Option<(u32, bc_sim::colony::street::Kind)>) {
    let v = Vehicle::new(c.s, c.x, c.yaw);
    let traffic = c.car.and_then(|id| bc_sim::colony::street::car(id, 0)).map(|o| (o.seed, o.kind));
    let kerb = c.kerb.and_then(town_foot::parked_car).map(|p| crate::town::parked_seed(&p));
    ((v, traffic.map(|o| o.0).or(kerb).unwrap_or(0)), traffic)
}

/// Whether a launch sequence at `t` seconds into `seq` still holds the suit in its bay's cradle:
/// until the catapult's throw ends, a moment before the cut to space.
fn holds_the_bay(seq: Seq, t: f32) -> bool {
    match seq {
        Seq::Boarding | Seq::Venting => true,
        Seq::Catapult => t < CATAPULT_SECS - RELEASE_LEAD,
        _ => false,
    }
}

/// What using a place is called on the prompt.
fn verb(spot: Spot, bay: Option<&Bay>) -> String {
    match (spot, bay) {
        (Spot::Cockpit, Some(Bay::Docked { suit })) => match suit.lacks() {
            lacks if lacks.is_empty() => "BOARD & LAUNCH INTO SPACE".into(),
            // (A sortie without them is a short one.)
            lacks => format!("BOARD & LAUNCH INTO SPACE · NO {} ON IT", lacks.join(", ")),
        },
        (Spot::Cockpit, Some(Bay::Out { .. })) => "COCKPIT: YOUR SUIT IS OUT".into(),
        (Spot::Cockpit, _) => "COCKPIT: THE GANTRY IS EMPTY".into(),
        (Spot::Airlock, _) => "AIRLOCK: OUT ONTO BAY ROW · Q  THE SPOKE LIFT DOWN TO THE TOWN".into(),
        (spot, _) => spot.name().into(),
    }
}

/// Once a frame, in game mode: the hangar's news, where the pilot is, their legs and eyes, what
/// they use, and the sequences; then what the bay and the page show.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_onfoot(
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    cmds: Res<UiCmds>,
    pointer: Res<PointerRes>,
    settings: Res<SettingsRes>,
    time: Res<Time<Real>>,
    net: NonSend<NetState>,
    game: NonSend<GameClient>,
    mut ui: ResMut<Ui>,
    mut me: ResMut<OnFoot>,
    mut indoors: ResMut<Indoors>,
    mut bay: ResMut<BayState>,
    mut log: ResMut<TerminalLog>,
    mut curtain: Query<&mut BackgroundColor, With<Curtain>>,
    (map, enter, mut base_view, mut town_view, mut town_at, mut town_cars): (
        Res<crate::map::MapOpen>,
        Res<crate::chat::Enter>,
        ResMut<BaseView>,
        ResMut<TownView>,
        ResMut<TownAt>,
        ResMut<TownCars>,
    ),
) {
    let now = now_s();
    let dt = time.delta_secs().min(0.1);
    // Walking keeps up with slow frames (`OWN_CATCH_UP`, a guide's `GUIDE_CATCH_UP`).
    let walk_dt = |guided: bool| time.delta_secs().min(if guided { GUIDE_CATCH_UP } else { OWN_CATCH_UP });
    let mut g = game.borrow_mut();
    let autopilot = g.autopilot;

    // What the server had to say.
    let mut refused = false;
    for (text, ok) in g.core.hangar.notes.drain(..) {
        refused |= !ok;
        ui.toast(if ok { text.clone() } else { format!("CAN'T: {}", text.to_uppercase()) });
        log.push(text, ok);
    }
    for (outcome, text) in g.core.hangar.sorties.drain(..) {
        me.outcome = Some(outcome);
        ui.news(text.clone(), outcome == Outcome::Lost);
        log.push(text, outcome != Outcome::Lost);
    }
    // Its payout sheet, under the news, and line by line in the terminals' log.
    for d in g.core.hangar.debriefs.drain(..) {
        ui.debrief(&d);
        let lines: Vec<String> = d.lines.iter().map(|l| format!("{} {:+} CR", l.what, l.cr)).collect();
        // A sortie that earned nothing says so, not an empty list.
        let paid = if lines.is_empty() { "NOTHING EARNED".into() } else { lines.join(" · ") };
        log.push(format!("DEBRIEF · {paid} · NET {:+} CR", d.net()), d.net() >= 0);
    }
    for text in g.core.hangar.news.drain(..) {
        ui.news(text.clone(), false);
        log.push(text, true);
    }

    // Where the pilot is.
    let place = g.core.hangar.place;
    if place != me.place {
        let before = me.place;
        match (before, place) {
            // A new session (or the link was reset): start afresh.
            (_, None) => *me = OnFoot::default(),
            (Some(Place::Hangar), Some(Place::Space)) if me.seq == Seq::Boarding => {
                me.start(Seq::Venting, now);
            }
            (Some(Place::Space), Some(Place::Hangar)) if me.outcome == Some(Outcome::Docked) => {
                me.climb_out();
                me.start(Seq::Arriving, now);
            }
            (_, Some(Place::Hangar)) => {
                me.deck = None;
                me.town = None;
                me.enter(now);
                // Up a spoke's lift from the town.
                if before == Some(Place::Town) {
                    me.rides += 1;
                }
            }
            // Down a spoke's lift to the ring's town: a cut, the screen fading back in at Hub
            // Gate's lift's door.
            (_, Some(Place::Town)) => {
                if me.town.is_none() {
                    // Back where they left the town (the server's wake), else out of Hub Gate's lift.
                    // (A new pilot, who has only just arrived: the boulevard ahead of them.)
                    let woken = g.core.hangar.wake.take().map(|w| town_foot::woken(&w));
                    me.town = Some(match (woken, before) {
                        (Some(w), _) => TownFoot::at(w),
                        (None, None) => TownFoot::at(town_foot::first_light()),
                        (None, Some(_)) => TownFoot::out(0),
                    });
                    *town_cars = TownCars::default();
                }
                me.done(now);
                // (Woken there, the Charter Board's word comes with the place, and no lift was
                // ridden.)
                if before == Some(Place::Hangar) {
                    ui.news("DOWN THE SPOKE · HUB GATE · CHARTER SQUARE", false);
                    me.rides += 1;
                }
            }
            // Out of the airlock onto Bay Row: a cut, the screen fading back in there.
            (_, Some(Place::Base)) => {
                if me.deck.is_none() {
                    me.deck = Some(DeckFoot::out(g.core.hangar.bay));
                }
                me.done(now);
            }
            // Woke in the suit they'd left out there, or launched by other means: flying.
            (_, Some(Place::Space)) => {
                if me.seq.indoors() {
                    me.done(now);
                }
            }
        }
        me.place = place;
    }

    // The sequences.
    let t = me.t(now);
    let skip =
        (keys.just_pressed(KeyCode::Space) && ui.playing() && !ui.panel_open()) || cmds.has(&UiCmd::Skip);
    match me.seq {
        Seq::Boarding if refused => me.seq = Seq::Walking,
        Seq::Boarding if t > ANSWER_SECS => {
            me.seq = Seq::Walking;
            ui.toast("FLIGHT CONTROL DIDN'T ANSWER");
        }
        s if s.skippable() && skip => {
            if s == Seq::Arriving {
                me.climb_out();
            }
            me.done(now);
        }
        Seq::Venting if t > VENT_SECS => me.start(Seq::Catapult, now),
        Seq::Catapult if t > CATAPULT_SECS => me.done(now),
        Seq::Arriving if t > ARRIVE_SECS => me.done(now),
        Seq::Entering if t > ENTER_SECS => me.seq = Seq::Walking,
        _ => {}
    }
    // The catapult fires as its throw ends on screen (or the launch is skipped, refused, or over):
    // the suit lets go of its bay's cradle and is thrown out of the door.
    if g.bay_hold && !holds_the_bay(me.seq, me.t(now)) {
        g.bay_hold = false;
    }
    let inside = me.seq.indoors() || matches!(place, Some(Place::Hangar | Place::Base | Place::Town));
    if indoors.0 != inside {
        indoors.0 = inside;
    }

    // On foot: legs, eyes and hands.
    let on_foot = me.seq == Seq::Walking && place == Some(Place::Hangar);
    let on_deck = me.seq == Seq::Walking && place == Some(Place::Base) && me.deck.is_some();
    let in_town = me.seq == Seq::Walking && place == Some(Place::Town) && me.town.is_some();
    let live = (on_foot || on_deck || in_town) && ui.playing() && !ui.panel_open();
    // The pilot's own legs and eyes this frame: keys and the mouse.
    let mut own = Stride::default();
    let mut look = Vec2::ZERO;
    if live {
        if pointer.0.flying() && motion.delta != Vec2::ZERO {
            look = motion.delta * SENSITIVITY * settings.0.sensitivity;
            if settings.0.invert_y {
                look.y = -look.y;
            }
        }
        // The dev hook's turn, as the mouse's.
        look += cmds.look();
        let axis = |pos: KeyCode, neg: KeyCode| (keys.pressed(pos) as i32 - keys.pressed(neg) as i32) as f32;
        own = Stride {
            forward: axis(KeyCode::KeyW, KeyCode::KeyS),
            right: axis(KeyCode::KeyD, KeyCode::KeyA),
            run: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
            jump: keys.pressed(KeyCode::Space),
        };
    }
    let used_key = (live && keys.just_pressed(KeyCode::KeyE)) || cmds.has(&UiCmd::Use);
    // Open season on foot (`bc_client_core::brawl`; the server judges): knocked down, the pilot lies
    // where they fell till they're up, their keys moving nothing; beside somebody down, E (held)
    // lifts them, before any car or lift door E would take.
    let afoot = on_deck || in_town;
    let hurt = g.core.hangar.hurt.clone().filter(|_| afoot);
    let down = hurt.as_ref().is_some_and(|h| h.down());
    if down {
        own = Stride::default();
        if let Some(t) = me.town.as_mut() {
            t.guide = None;
        }
        if let Some(d) = me.deck.as_mut() {
            d.guide = None;
        }
        me.brawl.down_since.get_or_insert(now);
    } else {
        me.brawl.down_since = None;
    }
    if let Some(h) = &hurt
        && h.heard != me.brawl.down_heard.0
    {
        me.brawl.down_heard = (h.heard, now);
    }
    let others: Vec<(u16, PersonPose)> =
        if afoot { g.core.people(now).into_iter().map(|(id, _, p)| (id, p)).collect() } else { Vec::new() };
    let mine = g.core.pose().filter(|p| afoot && !down && !p.driving());
    me.brawl.target = mine.and_then(|p| brawl::target(&p, &others)).map(|(id, _)| id);
    me.brawl.help = mine.and_then(|p| brawl::down_near(&p, &others));
    let used_key = match brawl::use_key(me.brawl.help, used_key.then_some(())) {
        _ if down => false,
        Some(Use::Help(id)) if used_key => {
            if me.brawl.helping.is_none_or(|(h, _, _)| h != id) {
                ask(&net, &g, &Request::Help { pilot: id, on: true });
                me.brawl.helping = Some((id, now, cmds.has(&UiCmd::Use)));
            }
            false
        }
        _ => used_key,
    };
    // Still at it while E is held and they're still there, down; let go, the server's told.
    if let Some((id, _, hook)) = me.brawl.helping
        && (down || me.brawl.help != Some(id) || !(hook || keys.pressed(KeyCode::KeyE)))
    {
        if others.iter().any(|(p, pose)| *p == id && pose.down()) {
            ask(&net, &g, &Request::Help { pilot: id, on: false });
        }
        me.brawl.helping = None;
    }
    // F on foot: a blow at whoever stands before them in reach (the prompt's, `brawl::target`); the
    // server judges it from its own poses with the same function. (At the wheel, F is the car's.)
    if live
        && !down
        && keys.just_pressed(KeyCode::KeyF)
        && now >= me.brawl.ready
        && let Some(p) = mine
    {
        me.brawl.ready = now + BLOW_COOL;
        me.brawl.swing = now + SWING;
        if let Some((id, _)) = brawl::target(&p, &others) {
            let x_cm = (p.x * 100.0).round() as i32;
            let s_cm = (p.s * 100.0).round() as i32;
            let yaw_mrad = (p.yaw.rem_euclid(std::f32::consts::TAU) * 1_000.0).round() as i32;
            ask(&net, &g, &Request::Strike { pilot: id, x_cm, s_cm, yaw_mrad });
        }
    }
    // While the swing plays, everyone else sees it (`PersonPose::strike`, on foot; what lands is
    // the server's word).
    let swinging = now < me.brawl.swing;
    let swung = move |p: PersonPose| PersonPose { strike: swinging && p.ride == 0, ..p };
    // Out on Bay Row: walked as in the bay, on the base's deck, their pose sent to the plaza; E at
    // their airlock's door takes them back in.
    let mut back_in = false;
    if on_deck && let Some(d) = me.deck.as_mut() {
        for cmd in &cmds.0 {
            if let UiCmd::WalkTo { spot } = cmd
                && let Some((route, facing)) = deck_foot::route(spot, d.bay, d.walker.feet)
            {
                d.guide = Some(Guide::new(route, Some(facing)));
            }
        }
        if look != Vec2::ZERO {
            d.walker.turn(-look.x, -look.y);
        }
        if own != Stride::default() {
            d.guide = None;
        }
        let mut left = walk_dt(d.guide.is_some());
        while left > 1e-4 {
            let h = left.min(0.1);
            left -= h;
            let stride = match d.guide.as_mut() {
                Some(guide) => {
                    let stride = guide.steer(&mut d.walker, h);
                    if guide.arrived() && guide.facing.is_none_or(|f| d.walker.heading().dot(f) > 0.97) {
                        d.guide = None;
                    }
                    stride
                }
                None => own,
            };
            d.walker.step(&deck_foot::GROUND, &stride, h);
        }
        d.at_door = deck_foot::at_the_airlock(&d.walker, d.bay);
        g.core.set_pose(Some(swung(deck_foot::pose_of(&d.walker))));
        if let (Some(t), Some(p)) = (net.get(), g.core.poll_pose(now)) {
            t.send_datagram(&p);
        }
        back_in = used_key && d.at_door && !ui.panel_open();
    }
    if back_in {
        me.airlock_until = now + 1.5;
        ask(&net, &g, &Request::LeaveBase);
    }
    // In the ring's town: walked as on Bay Row, on the ring's floor, all the way round it; E at a
    // car's side takes it (W/S the throttle and the brake, A/D the wheel, Space the handbrake, Tab
    // the driver's seat's view, E out again), and at a lift's door rides back up to the bay.
    let mut up_the_lift = false;
    let mut came_across = false;
    if in_town && let Some(t) = me.town.as_mut() {
        // Down another spoke, across the hub (`Request::RideAcross`): out of that lift's door, the
        // screen fading back in, the district's name said.
        if let Some(to) = g.core.hangar.across.take() {
            t.walker = town_foot::out_of_the_lift(to);
            t.guide = None;
            t.district = None;
            t.traffic = Traffic::default();
            (t.lift, t.car, t.jack) = (None, None, None);
            came_across = true;
        }
        for cmd in &cmds.0 {
            if let UiCmd::WalkTo { spot } = cmd
                && t.drive.is_none()
                && let Some((route, facing)) = town_foot::route(spot, t.walker.feet)
            {
                t.guide = Some(Guide::new(route, Some(facing)));
            }
        }
        // What's been taken out of the town's crowd: the server's word, the pilot's own a moment
        // sooner (`bc_client_core::taken`). The kerbs empty, the cars left about (anyone's to take),
        // the traffic's cars gone, and the looks of those out of the traffic.
        {
            let clock = g.core.colony_tick(now).0;
            if let Some(id) = t.mine.settle(&g.core.hangar.taken, clock) {
                ask(&net, &g, &Request::TakeLeft { id });
            }
            let said = &g.core.hangar.taken;
            let taken: Vec<(i32, i32)> = t
                .mine
                .kerbs(said)
                .into_iter()
                .filter_map(town_foot::parked_car)
                .map(|v| town_foot::parked_id(&v))
                .collect();
            if town_cars.taken != taken {
                town_cars.taken = taken;
            }
            let left = t.mine.left_about(said);
            let cars: Vec<(Vehicle, u32)> = left.iter().map(|c| left_car(c).0).collect();
            if town_cars.left != cars {
                town_cars.left = cars;
            }
            t.left_ids = left.iter().map(|c| c.id).collect();
            let jacked: Vec<_> = left.iter().chain(&t.held).filter_map(|c| left_car(c).1).collect();
            if town_cars.jacked != jacked {
                town_cars.jacked = jacked;
            }
            t.traffic.set_taken(&t.mine.lanes(said));
        }
        // The traffic round them, braking for whoever and whatever's in its lanes: the pilot and
        // their car, the other pilots near, the cars left about, the Watch's.
        {
            let at = t.feet();
            let mut way: Vec<InTheWay> = Vec::new();
            way.push(t.drive.as_ref().map_or(InTheWay::on_foot(at.x, at.s), InTheWay::car));
            way.extend(town_cars.left.iter().map(|(v, _)| InTheWay::car(v)));
            way.extend(t.pursuit.cars().map(InTheWay::car));
            for (_, _, p) in
                g.core.people(now).iter().filter(|(_, _, p)| p.floor == bc_proto::presence::RING_DECK)
            {
                way.push(if p.driving() {
                    InTheWay::car(&Vehicle::new(p.s, p.x, p.yaw))
                } else {
                    InTheWay::on_foot(p.x, p.s)
                });
            }
            t.traffic.step(at, TOWN_TRAFFIC, g.core.colony_tick(now), walk_dt(false), &way);
            if town_cars.traffic != t.traffic.cars() {
                town_cars.traffic = t.traffic.cars().to_vec();
            }
            if town_cars.gone != t.traffic.taken() {
                town_cars.gone = t.traffic.taken().to_vec();
            }
            town_cars.traffic_reach = TOWN_TRAFFIC;
        }
        // The cars round them this frame: the kerbs', the ones they left, the traffic's.
        {
            let left: Vec<Vehicle> = town_cars.left.iter().map(|(v, _)| *v).collect();
            let at = t.feet();
            t.cars.gather(at, 45.0, &town_cars.taken, &left, t.traffic.cars());
        }
        // Who's hailing a ride round them: not those down, or riding with somebody, or run off.
        {
            let gone: Vec<u32> = g.core.hangar.street.iter().chain(&t.struck).map(|d| d.id).collect();
            t.hailing = town_foot::hailing(t.feet(), &gone);
            t.hailing.retain(|(r, _)| !t.loose.has(r.id));
        }
        let mut got_out = false;
        // What they've done that the Watch minds that only this screen sees, this frame (the
        // server sees the rest: somebody run down, driving where people walk).
        let mut offences: Vec<Offence> = Vec::new();
        t.knock_wait = (t.knock_wait - dt).max(0.0);
        if t.drive.is_some() {
            let drive = Drive { throttle: own.forward, steer: -own.right, handbrake: own.jump };
            if t.drive_on(&drive, look, walk_dt(false), dt) && t.knock_wait <= 0.0 {
                t.knock_wait = 1.5;
                offences.push(Offence::Knock);
            }
            // Somebody run down: the server's told (it checks they were there, everyone sees them
            // down, and the Watch knows); here they're down at once.
            let clock = g.core.colony_tick(now);
            t.struck.retain(|d| d.until > clock.0 && !g.core.hangar.street.iter().any(|o| o.id == d.id));
            let down: Vec<u32> = g.core.hangar.street.iter().chain(&t.struck).map(|d| d.id).collect();
            if let Some(v) = t.drive
                && let Some(p) = town_foot::struck(&v, clock, &down, &t.loose)
            {
                ask(&net, &g, &Request::Hit { person: p.id });
                let at = DeckPos::new(RING, p.x, bc_sim::colony::town::deck_s(p.t), 0.0).wrapped();
                t.struck.push(bc_econ::wire::Down {
                    id: p.id,
                    x: at.x,
                    s: at.s,
                    yaw: v.yaw,
                    until: clock.0 + 25 * bc_sim::TICK_HZ,
                    away: false,
                });
            }
            // Another pilot on foot run down: the server judges it from its own poses of both (and
            // everyone sees them lying there, by its word); asked once a while for each.
            t.ran.retain(|(_, at)| now - *at < 3.0);
            if let Some(v) = t.drive
                && let Some(id) = town_foot::struck_pilot(&v, &others)
                && !t.ran.iter().any(|(r, _)| *r == id)
            {
                ask(&net, &g, &Request::RunDown { pilot: id });
                t.ran.push((id, now));
            }
            // Fares (F): stopped at the kerb by someone hailing, they'll ride to another lift's
            // square; stopped in that one, they're set down and pay.
            let fare = g.core.hangar.fare;
            t.fare_there =
                t.drive.is_some_and(|v| fare.is_some_and(|(to, _)| town_foot::fare_is_there(&v, to)));
            t.hail = match (t.drive, fare) {
                (Some(v), None) => town_foot::fare_at_hand(&v, &t.hailing, t.hail.map(|r| r.id)),
                _ => None,
            };
            if live && keys.just_pressed(KeyCode::KeyF) {
                if t.fare_there {
                    ask(&net, &g, &Request::DropFare);
                } else if let Some(r) = t.hail {
                    if t.heat == 0 {
                        ask(&net, &g, &Request::TakeFare { person: r.id });
                    } else {
                        ui.toast("NOBODY RIDES WITH THE WATCH AFTER YOU");
                    }
                }
            }
            if live && keys.just_pressed(KeyCode::Tab) {
                t.seat_view = !t.seat_view;
                t.orbit = Vec2::ZERO;
            }
            let slow = t.drive.is_some_and(|v| v.speed.abs() < TOWN_GET_OUT);
            if used_key
                && slow
                && let Some(car) = t.get_out()
            {
                // Left where it stands, for anyone (the server's to say: here at once).
                let at = DeckPos::new(RING, car.x, car.s, 0.0).wrapped();
                let yaw = car.yaw.rem_euclid(std::f32::consts::TAU);
                ask(
                    &net,
                    &g,
                    &Request::LeaveCar {
                        x_cm: (at.x * 100.0).round() as i32,
                        s_cm: (at.s * 100.0).round() as i32,
                        yaw_mrad: (yaw * 1_000.0).round() as i32,
                    },
                );
                let from = t.held.take().unwrap_or_else(|| left_from(None, None));
                let tick = g.core.colony_tick(now).0;
                t.mine.left(bc_econ::wire::LeftCar { x: at.x, s: at.s, yaw, at: tick, ..from }, tick);
                town_cars.driving = None;
                got_out = true;
            }
        } else {
            if look != Vec2::ZERO {
                t.walker.turn(-look.x, -look.y);
            }
            if own != Stride::default() {
                t.guide = None;
            }
            let mut left = walk_dt(t.guide.is_some());
            while left > 1e-4 {
                let h = left.min(0.1);
                left -= h;
                let stride = match t.guide.as_mut() {
                    Some(guide) => {
                        let stride = guide.steer(&mut t.walker, h);
                        if guide.arrived() && guide.facing.is_none_or(|f| t.walker.heading().dot(f) > 0.97) {
                            t.guide = None;
                        }
                        stride
                    }
                    None => own,
                };
                t.walker.step(&town_foot::Street(&t.cars), &stride, h);
            }
            // On round the ring: where its `s` wraps, a guide's way is a turn off.
            if town_foot::keep_round(&mut t.walker) {
                t.guide = None;
            }
        }
        let at = t.feet();
        // Where the car they drive is, for whoever draws it.
        if let (Some(v), Some((car, _))) = (t.drive.as_ref(), town_cars.driving.as_mut())
            && *car != *v
        {
            *car = *v;
        }
        // What E would take: a lift's door looked at, a car at the kerb (or one left about), or one
        // of the traffic's stopped in the road beside them. Of those in reach, the one they look at
        // most squarely, else the nearest (`town_foot::pick`): E does what they look at.
        (t.lift, t.car, t.jack) = (None, None, None);
        if t.drive.is_none() {
            enum AtHand {
                Lift(u16),
                Car(Vehicle, Option<usize>),
                Jack(bc_client_core::traffic::Shown),
            }
            let look = t.walker.look();
            let mut things: Vec<(AtHand, f32, f32)> = Vec::new();
            if let Some(k) = town_foot::lift_in_view(&t.walker) {
                let (x, lt) = bc_sim::colony::town::lift_door(k);
                let s = bc_sim::colony::town::deck_s(lt);
                things.push((AtHand::Lift(k), 0.0, town_foot::facing(at, look, x, s)));
            }
            let left: Vec<Vehicle> = town_cars.left.iter().map(|(v, _)| *v).collect();
            for (v, k, far) in town_foot::cars_at_hand(at, &town_cars.taken, &left) {
                things.push((AtHand::Car(v, k), far, town_foot::facing(at, look, v.x, v.s)));
            }
            for (c, far) in t.traffic.all_at_hand(at, town_foot::CAR_USE) {
                things.push((AtHand::Jack(c), far, town_foot::facing(at, look, c.car.x, c.s)));
            }
            match town_foot::pick(things) {
                Some(AtHand::Lift(k)) => t.lift = Some(k),
                Some(AtHand::Car(v, k)) => t.car = Some((v, k)),
                Some(AtHand::Jack(c)) => t.jack = Some(c),
                None => {}
            }
        }
        // Q at a lift's door: up its spoke, across the hub and down another to its square, the
        // quick way round the ring (R picks which).
        if let Some(k) = t.lift
            && live
            && !down
            && !ui.panel_open()
        {
            if keys.just_pressed(KeyCode::KeyR) {
                t.across = t.across % (bc_sim::colony::town::LIFTS - 1) + 1;
            }
            if keys.just_pressed(KeyCode::KeyQ) {
                let to = (k + t.across) % bc_sim::colony::town::LIFTS;
                ask(&net, &g, &Request::RideAcross { to });
            }
        }
        if used_key && !got_out && !ui.panel_open() && t.drive.is_none() {
            if t.lift.is_some() {
                up_the_lift = true;
            } else if let Some((car, left)) = t.car {
                // It keeps its look: the one it had at the kerb, or where it was left. The server's
                // told (somebody's car: the Watch minds, worse in sight of one of its own).
                let tick = g.core.colony_tick(now).0;
                let seed = match left {
                    Some(k) if k < town_cars.left.len() => {
                        let id = t.left_ids.get(k).copied().unwrap_or(0);
                        if id != 0 {
                            ask(&net, &g, &Request::TakeLeft { id });
                        }
                        let from = t.mine.left_about(&g.core.hangar.taken).into_iter().find(|c| c.id == id);
                        let (kerb, traffic) = from.map_or((None, None), |c| (c.kerb, c.car));
                        t.held = Some(left_from(kerb, traffic));
                        t.mine.took_left(id, tick);
                        town_cars.left.remove(k).1
                    }
                    _ => {
                        let kerb = town_foot::kerb_of(&car);
                        if let Some(kerb) = kerb {
                            ask(&net, &g, &Request::TakeParked { kerb });
                            t.mine.took_parked(kerb, tick);
                        }
                        t.held = Some(left_from(kerb, None));
                        crate::town::parked_seed(&car)
                    }
                };
                town_cars.driving = Some((car, seed));
                t.take(car);
                ui.toast("A CAR FROM THE KERB · W/S THROTTLE AND BRAKE · A/D THE WHEEL · SPACE HANDBRAKE · TAB THE VIEW");
            } else if let Some(c) = t.jack.take() {
                // Out of the traffic and theirs: its driver's left standing, and says so (the server's
                // told: the Watch minds, the more for one of its own).
                t.traffic.take(c.car.id);
                ask(&net, &g, &Request::Jack { car: c.car.id });
                t.mine.jacked(c.car.id, g.core.colony_tick(now).0);
                t.held = Some(left_from(None, Some(c.car.id)));
                town_cars.jacked.push((c.car.seed, c.car.kind));
                let car = c.vehicle();
                town_cars.driving = Some((car, c.car.seed));
                t.take(car);
                ui.toast("TAKEN FROM ITS DRIVER · W/S THROTTLE AND BRAKE · A/D THE WHEEL · SPACE HANDBRAKE · TAB THE VIEW");
            }
        }
        // The Watch: what only this screen saw them do, told the server (it holds their heat, up
        // with what they've done and down with time, and says so); its units near them, the
        // server's, drawn where it says; and stopped when one of them has them (the server's
        // word: its fine of the heat it holds, and their car goes with it).
        for o in offences {
            ask(&net, &g, &Request::Offence { what: o });
        }
        t.pursuit.hear(g.core.hangar.units_heard, &g.core.hangar.units);
        t.pursuit.step(walk_dt(false));
        let (near, mid, _) = &g.core.hangar.crowd;
        t.loose.hear(g.core.hangar.crowd_heard, near, mid);
        t.loose.step(walk_dt(false));
        let level = g.core.hangar.heat;
        // What the Watch made of what they did, every time: who saw it and what it leaves them at,
        // or that nobody did (seen, not done). A rise it explains isn't said again below.
        let watched = std::mem::take(&mut g.core.hangar.watched);
        for (what, seen, after) in watched {
            if !seen {
                ui.toast(what.unseen_line());
            } else if after > t.heat.max(t.said_heat) {
                ui.news(format!("{} · {}", what.seen_line(), watch::stars(after)), true);
                t.said_heat = after;
            } else if t.said_at.is_none_or(|(o, at)| o != what || now - at > 5.0) {
                // (A knock a second in a chase is said once in a while.)
                let held = match after {
                    0 => "THE WATCH IS TOLD".to_string(),
                    l => format!("STILL {}", watch::stars(l)),
                };
                ui.toast(format!("{} · {held}", what.seen_line()));
                t.said_at = Some((what, now));
            }
        }
        if level != t.heat {
            if level > t.heat {
                if level > t.said_heat {
                    ui.news(format!("THE WATCH WANTS YOU · {}", watch::stars(level)), true);
                }
            } else if level == 0 && t.pursuit.near(t.feet(), bc_sim::colony::watch::AFOOT.0) {
                // Cleared with one of its units at hand (none lets it cool in its sight): stopped,
                // and the fine's note is on its way. More than a ticket, the car goes with it (the
                // server drops it too).
                if t.heat > bc_sim::colony::watch::TICKET && t.get_out().is_some() {
                    town_cars.driving = None;
                    t.held = None;
                }
            } else {
                ui.toast(match level {
                    0 => "THE WATCH HAS LOST INTEREST".to_string(),
                    l => format!("THE WATCH IS LOSING INTEREST · {}", watch::stars(l)),
                });
            }
            t.heat = level;
            t.said_heat = t.said_heat.min(level);
        }
        // (The first time, what it means.)
        if level > 0 && !t.told_watch {
            t.told_watch = true;
            ui.toast("ITS UNITS ARE COMING · IF THEY STOP YOU WITH ONE NEAR, YOU'RE FINED · LOSE THEM AND IT COOLS");
        }
        // The other pilots near: the cars the town's people step aside from.
        let people = g.core.people(now);
        let in_town = |p: &PersonPose| p.floor == bc_proto::presence::RING_DECK;
        let mut movers: Vec<town_foot::Mover> = t.drive.iter().map(town_foot::Mover::of).collect();
        movers.extend(
            people.iter().filter(|(_, _, p)| in_town(p) && p.driving()).map(|(_, _, p)| town_foot::Mover {
                x: p.x,
                s: p.s,
                yaw: p.yaw,
                speed: p.speed,
            }),
        );
        drop(people);
        let watch: Vec<Vehicle> = t.pursuit.cars().copied().collect();
        if town_cars.watch != watch {
            town_cars.watch = watch;
        }
        let hounds: Vec<Vehicle> = t.pursuit.hounds().copied().collect();
        if town_cars.hounds != hounds {
            town_cars.hounds = hounds;
        }
        if town_cars.movers != movers {
            town_cars.movers = movers;
        }
        let down: Vec<bc_econ::wire::Down> = g.core.hangar.street.iter().chain(&t.struck).copied().collect();
        if town_cars.down != down {
            town_cars.down = down;
        }
        if town_cars.loose != t.loose {
            town_cars.loose.clone_from(&t.loose);
        }
        // A district's name on the way into it.
        let (district, name) = town_foot::district_from(at.s, t.district);
        if t.district.is_some_and(|d| d != district) {
            ui.toast(name);
        }
        t.district = Some(district);
        let pose = match &t.drive {
            Some(v) => town_foot::pose_driving(v),
            None => town_foot::pose_of(&t.walker),
        };
        g.core.set_pose(Some(swung(pose)));
        if let (Some(tr), Some(p)) = (net.get(), g.core.poll_pose(now)) {
            tr.send_datagram(&p);
        }
    } else if let Some(t) = me.town.as_mut() {
        t.guide = None;
        t.lift = None;
        t.car = None;
        t.jack = None;
        t.pursuit.clear();
        t.loose.clear();
    }
    if up_the_lift {
        ask(&net, &g, &Request::LeaveTown);
    }
    if came_across {
        me.done(now);
        me.rides += 1;
    }
    // (Out of the town, a word of the Watch's or a ride across said as they left is forgotten.)
    if !in_town {
        g.core.hangar.watched.clear();
        g.core.hangar.across = None;
    }
    if !on_deck && !in_town {
        g.core.set_pose(None);
    }
    let hangar_bay = g.core.hangar.view.as_ref().map(|v| v.bay.clone());
    let cosmetics = bc_sim::content::cosmetics::Owned(g.core.hangar.view.as_ref().map_or(0, |v| v.cosmetics));
    if on_foot {
        for cmd in &cmds.0 {
            if let UiCmd::WalkTo { spot: slug } = cmd
                && let Some(spot) = Spot::from_slug(slug)
            {
                let (_, facing) = spot.stand();
                let route = me.layout.route(me.walker.feet, spot);
                me.guide = Some(Guide::new(route, Some(facing)));
            }
        }
        // The autopilot walks to the cockpit and launches whatever stands in the gantry.
        if autopilot
            && me.guide.is_none()
            && me.focus != Some(Spot::Cockpit)
            && matches!(hangar_bay, Some(Bay::Docked { .. }))
        {
            let (_, facing) = Spot::Cockpit.stand();
            let route = me.layout.route(me.walker.feet, Spot::Cockpit);
            me.guide = Some(Guide::new(route, Some(facing)));
        }
        let me = &mut *me;
        if look != Vec2::ZERO {
            me.walker.turn(-look.x, -look.y);
        }
        if own != Stride::default() {
            // The pilot's own feet take over.
            me.guide = None;
        }
        // In slices, so a slow frame walks as far as a fast one would (the guide's stride while it
        // walks them, then their own).
        let mut left = walk_dt(me.guide.is_some());
        while left > 1e-4 {
            let h = left.min(0.1);
            left -= h;
            let stride = match me.guide.as_mut() {
                Some(guide) => {
                    let stride = guide.steer(&mut me.walker, h);
                    if guide.arrived() && guide.facing.is_none_or(|f| me.walker.heading().dot(f) > 0.97) {
                        me.guide = None;
                    }
                    stride
                }
                None => own,
            };
            me.walker.step(&me.layout, &stride, h);
        }
        me.focus = Layout::spot_in_view(me.walker.eye(), me.walker.look());
        // Q at the airlock: the spoke's lift down to the ring's town.
        if live && keys.just_pressed(KeyCode::KeyQ) && me.focus == Some(Spot::Airlock) && !ui.panel_open() {
            me.airlock_until = now + 1.5;
            ask(&net, &g, &Request::EnterTown);
        }

        // Using what's in view.
        let used = used_key || (autopilot && me.focus == Some(Spot::Cockpit) && me.guide.is_none());
        if used
            && !ui.panel_open()
            && let Some(spot) = me.focus
        {
            match (spot, &hangar_bay) {
                (Spot::Cockpit, Some(Bay::Docked { suit })) => {
                    me.launching = Some(suit.clone());
                    me.from = (me.walker.eye(), me.walker.look());
                    me.start(Seq::Boarding, now);
                    // Out into space, the suit rides the bay's cradle in its door until the
                    // catapult fires at the end of the sequence (`release_bay`).
                    g.bay_hold = true;
                    ask(&net, &g, &Request::Launch);
                }
                (Spot::Cockpit, Some(Bay::Out { .. })) => ui.toast("YOUR SUIT IS OUT IN THE SECTOR"),
                (Spot::Cockpit, _) => ui.toast("THE GANTRY IS EMPTY: BUILD A SUIT AT THE FABRICATOR"),
                // Out onto Bay Row, the base's deck (the screen cuts there once the server says so).
                (Spot::Airlock, _) => {
                    me.airlock_until = now + 1.5;
                    ask(&net, &g, &Request::EnterBase);
                }
                (terminal, _) => ui.panel = Panel::Terminal(terminal),
            }
        }
    } else {
        me.focus = None;
        me.guide = None;
    }

    // In the sector: Enter docks where the suit is docked or coming in to (`dock::enter_docks`,
    // where the HUD's marker says so); anywhere else it opens the radio, and on the chart it sets a
    // course. The radio (`chat.rs`) decided where this press went, earlier in the frame.
    let flying = place == Some(Place::Space) && me.seq == Seq::Walking;
    if flying && ui.playing() && !ui.panel_open() && !map.0 && enter.0 == dock::EnterKey::Dock {
        ask(&net, &g, &Request::Dock);
    }
    // In the sector: 1-4 use the rack's consumables (the hotbar), while the suit is alive.
    if flying && ui.playing() && !ui.panel_open() && !map.0 && g.core.world.own.is_some_and(|o| o.alive) {
        let keys_kits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];
        for (key, kit) in keys_kits.into_iter().zip(Kit::ALL) {
            if keys.just_pressed(key) {
                let have = g.core.world.own.is_some_and(|o| Kits(o.kits).get(kit) > 0);
                if have {
                    ask(&net, &g, &Request::UseKit { kit });
                } else {
                    ui.toast(format!("NO {} IN THE RACK", kit.name().to_uppercase()));
                }
            }
        }
    }
    // Requests from the terminals (launching and docking are the bay's own business).
    for cmd in &cmds.0 {
        if let UiCmd::Hangar { req } = cmd
            && !matches!(req, Request::Launch | Request::Dock)
        {
            ask(&net, &g, req);
        }
    }

    // What the bay shows.
    let t = me.t(now);
    let (offset, vel) = me.suit_motion(now);
    bay.suit = match me.seq {
        Seq::Boarding | Seq::Venting | Seq::Catapult => me.launching.clone(),
        _ => match &hangar_bay {
            Some(Bay::Docked { suit }) => Some(suit.clone()),
            _ => None,
        },
    };
    // Its paint: the console's draft while the page tries one on (anything may be tried), else
    // as the pilot may show it. The draft goes with the console.
    for cmd in &cmds.0 {
        if let UiCmd::PaintPreview { paint } = cmd {
            bay.preview = *paint;
        }
    }
    if !matches!(ui.panel, Panel::Terminal(_)) {
        bay.preview = None;
    }
    bay.look = match &bay.suit {
        Some(suit) => {
            use bc_sim::content::cosmetics::{Owned, default_livery, worn};
            let own = default_livery(suit.line, bc_proto::Faction::Colonies);
            match bay.preview {
                Some(p) => worn(Some(p.livery()), p.decal, own, Owned(u32::MAX)),
                None => {
                    worn(suit.paint.map(|p| p.livery()), suit.paint.map_or(0, |p| p.decal), own, cosmetics)
                }
            }
        }
        None => Default::default(),
    };
    bay.boarded = match me.seq {
        Seq::Boarding | Seq::Venting | Seq::Catapult => true,
        Seq::Arriving => t < ARRIVE_SECS - 1.0,
        _ => false,
    };
    bay.doors = match me.seq {
        Seq::Venting => ((t - KLAXON_SECS) / DOOR_SECS).clamp(0.0, 1.0),
        Seq::Catapult => 1.0,
        Seq::Arriving => 1.0 - ((t - GLIDE_SECS * 0.72) / DOOR_SECS).clamp(0.0, 1.0),
        _ => 0.0,
    };
    // The tunnel's outer doors open after the bay's, and shut behind a suit coming in.
    bay.outer = match me.seq {
        Seq::Venting => ((t - KLAXON_SECS - 0.5) / DOOR_SECS).clamp(0.0, 1.0),
        Seq::Catapult => 1.0,
        Seq::Arriving => 1.0 - ((t - 0.3) / DOOR_SECS).clamp(0.0, 1.0),
        _ => 0.0,
    };
    bay.alarm =
        matches!(me.seq, Seq::Venting | Seq::Catapult) || (me.seq == Seq::Arriving && bay.doors > 0.0);
    bay.offset = offset;
    bay.vel = vel;
    (bay.thrust, bay.boost) = match me.seq {
        Seq::Catapult => (Vec3::Z, true),
        Seq::Arriving if t < GLIDE_SECS => (-Vec3::Z * (1.0 - t / GLIDE_SECS), false),
        _ => (Vec3::ZERO, false),
    };
    // The airlock's door opens as the pilot comes in (or goes to leave), and closes after them.
    let open = (me.seq == Seq::Entering && t < ENTER_SECS * 0.8) || now < me.airlock_until;
    bay.airlock = if open { (bay.airlock + dt * 2.5).min(1.0) } else { (bay.airlock - dt * 1.5).max(0.0) };
    if let Ok(mut c) = curtain.single_mut() {
        let want = Color::srgba(0.0, 0.0, 0.0, me.curtain(now));
        if c.0 != want {
            c.0 = want;
        }
    }

    // What the page shows.
    ui.place = match place {
        Some(Place::Hangar) => "hangar",
        Some(Place::Space) => "space",
        Some(Place::Base) => "base",
        Some(Place::Town) => "town",
        None => "",
    };
    ui.on_foot = on_foot || on_deck || in_town;
    ui.driving = in_town && me.town.as_ref().is_some_and(|t| t.drive.is_some());
    // On the base's deck: the base drawn round where they stand.
    let base_now = me
        .deck
        .as_ref()
        .map_or(BaseView { active: false, ..*base_view }, |d| BaseView { active: true, s: d.feet().s });
    if *base_view != base_now {
        *base_view = base_now;
    }
    // In the ring's town: the town drawn round where they stand (or drive).
    let town_now = TownView { active: me.town.is_some(), sync: false };
    if *town_view != town_now {
        *town_view = town_now;
    }
    if let Some(t) = &me.town {
        let at = t.feet();
        let here = TownAt { s: at.s, x: at.x };
        if *town_at != here {
            *town_at = here;
        }
    }
    ui.sequence = me.seq != Seq::Walking;
    // (Down, helping somebody up, or somebody down at hand: those first, anywhere on foot.)
    ui.prompt = match me.seq {
        Seq::Walking if down => {
            let h = g.core.hangar.hurt.clone().unwrap_or_default();
            let left = (f64::from(h.down_s) - (now - me.brawl.down_heard.1)).max(0.0).ceil();
            match (&h.helper, &h.by) {
                (Some(helper), _) => format!("DOWN · {} IS HELPING YOU UP", helper.to_uppercase()),
                (None, Some(by)) => format!("DOWN · UP IN {left:.0} S · {}", by.to_uppercase()),
                (None, None) => format!("DOWN · UP IN {left:.0} S"),
            }
        }
        Seq::Walking if let Some((id, since, _)) = me.brawl.helping => {
            let name = g.core.hangar.people.get(&id).map_or(String::new(), |n| n.to_uppercase());
            let held = ((now - since) / (bc_sim::colony::brawl::HELP_TICKS as f64 / bc_sim::TICK_HZ as f64))
                .min(1.0);
            format!("HELPING {name} UP · {:.0}%", held * 100.0)
        }
        Seq::Walking if afoot && let Some(id) = me.brawl.help => {
            let name = g.core.hangar.people.get(&id).map_or(String::new(), |n| n.to_uppercase());
            format!("E  HOLD TO HELP {name} UP")
        }
        Seq::Walking if on_foot => {
            me.focus.map_or_else(String::new, |s| format!("E  {}", verb(s, hangar_bay.as_ref())))
        }
        Seq::Walking if on_deck => match me.deck.as_ref() {
            Some(d) if d.at_door => "E  AIRLOCK: BACK INTO YOUR BAY".into(),
            _ => String::new(),
        },
        Seq::Walking if in_town => match me.town.as_ref() {
            Some(TownFoot { drive: Some(v), hail, hailing, fare_there, heat, .. }) => {
                let kmh = (v.speed.abs() * 3.6).round();
                let aboard = g.core.hangar.fare.is_some();
                let near = hailing.first().is_some_and(|(_, d)| *d < town_foot::PULL_UP);
                let fare = match hail {
                    _ if *fare_there => " · F  SET YOUR FARE DOWN".into(),
                    _ if aboard || !near => String::new(),
                    _ if *heat > 0 => " · NOBODY RIDES WITH THE WATCH AFTER YOU".into(),
                    Some(r) => bc_econ::wire::fare_for(r.id).map_or(String::new(), |(to, pay)| {
                        let who = town_foot::person_name(r.id).to_uppercase();
                        let to = bc_sim::colony::town::lift_name(to).to_uppercase();
                        format!(" · F  TAKE {who} TO {to}, {pay} CR")
                    }),
                    None => " · PULL IN BY THEM AND STOP".into(),
                };
                if v.speed.abs() < TOWN_GET_OUT {
                    format!("{kmh:.0} KM/H · E  GET OUT{fare}")
                } else {
                    format!("{kmh:.0} KM/H{fare}")
                }
            }
            Some(t) if let Some(k) = t.lift => {
                let to = (k + t.across) % bc_sim::colony::town::LIFTS;
                format!(
                    "E  UP TO YOUR BAY · Q  ACROSS THE HUB TO {} · R  ANOTHER",
                    bc_sim::colony::town::lift_name(to).to_uppercase()
                )
            }
            Some(TownFoot { car: Some((v, left)), .. }) => {
                let cab = left.is_none() && town_foot::kerb_of(v).is_some_and(street::is_cab);
                if cab { "E  TAKE THE CAB" } else { "E  TAKE THE CAR" }.into()
            }
            Some(t) if t.jack.is_some() => "E  TAKE THE CAR FROM ITS DRIVER".into(),
            _ => String::new(),
        },
        s if s.skippable() => "SPACE  SKIP".into(),
        _ => String::new(),
    };
    // A blow that would land, after whatever E would do there (a car, a lift's door: never hidden
    // by somebody standing in front).
    if me.seq == Seq::Walking
        && afoot
        && !down
        && me.brawl.helping.is_none()
        && me.town.as_ref().is_none_or(|t| t.drive.is_none())
        && let Some(id) = me.brawl.target
    {
        let name = g.core.hangar.people.get(&id).map_or(String::new(), |n| n.to_uppercase());
        let strike = format!("F  STRIKE {name}");
        ui.prompt = if ui.prompt.is_empty() { strike } else { format!("{} · {strike}", ui.prompt) };
    }
    // Indoors (the bay, the deck, the town, a sequence): the bay's line, and how fed the pilot is once
    // the server has said. Flying, the HUD has the corner.
    ui.bay_line = if inside {
        let fed = g.core.hangar.fed().map_or(String::new(), |f| format!(" · {}", f.tag()));
        // In the town, wanted: the Watch's heat.
        let heat = match me.town.as_ref().map_or(0, |t| t.heat) {
            0 => String::new(),
            l => format!(" · WATCH {}", watch::stars(l)),
        };
        // And the way home: the nearest spoke's lift, once it's out of reach.
        let lift = me.town.as_ref().map_or(String::new(), |t| {
            let yaw = t.drive.map_or(t.walker.yaw, |v| v.yaw);
            // With a fare aboard, the way to the square they asked for, and what they pay.
            if let Some((to, pay)) = g.core.hangar.fare {
                let (far, arrow) = town_foot::way_to_lift(t.feet(), yaw, Some(to));
                let gate = bc_sim::colony::town::lift_name(to);
                return format!(" · FARE FOR {gate} {arrow} {:.1} KM · {pay} CR", far / 1_000.0);
            }
            match town_foot::way_to_a_lift(t.feet(), yaw) {
                (far, _) if far < 25.0 => String::new(),
                (far, arrow) if far < 950.0 => {
                    format!(" · LIFT {arrow} {:.0} M", (far / 10.0).round() * 10.0)
                }
                (far, arrow) => format!(" · LIFT {arrow} {:.1} KM", far / 1_000.0),
            }
        });
        let hp =
            g.core.hangar.hurt.as_ref().and_then(|h| h.tag()).map_or(String::new(), |t| format!(" · {t}"));
        // The suit in the bay, if it came home the worse.
        let suit = g.core.hangar.view.as_ref().filter(|v| v.mend > 0).map_or("", |_| " · SUIT DAMAGED");
        format!(
            "BAY {:02} · {} CR{fed}{hp}{suit}{heat}{lift}",
            g.core.hangar.bay,
            thousands(g.core.hangar.credits())
        )
    } else {
        String::new()
    };
    // In the town: the radar (the blocks round them, the lifts, the Watch's cars after them, and
    // where they're bound).
    let radar = me.town.as_ref().filter(|_| in_town && me.seq == Seq::Walking).map(|t| {
        let yaw = t.drive.map_or(t.walker.yaw, |v| v.yaw);
        let after: Vec<Vehicle> = t.pursuit.cars().chain(t.pursuit.hounds()).copied().collect();
        let free = t.drive.is_some() && g.core.hangar.fare.is_none() && t.heat == 0;
        let hailing: Vec<_> = t.hailing.iter().filter(|_| free).map(|(r, _)| *r).collect();
        town_foot::radar(t.feet(), yaw, &after, g.core.hangar.fare.map(|(to, _)| to), &hailing)
    });
    if ui.radar != radar {
        ui.radar = radar;
    }
}

/// Knocked down since then (the page's clock, s): how far the view has eased to the ground, 0 to 1.
fn lying(me: &OnFoot, now: f64) -> f32 {
    me.brawl.down_since.map_or(0.0, |t| ((now - t) as f32 / DOWN_DROP).clamp(0.0, 1.0))
}

/// The view from the ground, `k` of the way there: the eye lowered towards the floor along `up`,
/// and the view rolled about `look` (Gates' wounded view). The eye moved, and the up.
fn laid(look: Vec3, up: Vec3, k: f32) -> (Vec3, Vec3) {
    let drop = (bc_sim::foot::EYE - DOWN_EYE) * k;
    let rolled = Quat::from_axis_angle(look.normalize_or(Vec3::Z), DOWN_ROLL * k) * up;
    (-up * drop, rolled)
}

/// The suit's console's view of the suit in its gantry (`Refit`), while its tab is open.
#[derive(Resource, Default)]
pub struct RefitView(pub Refit);

/// Where a tag's line ends on each of the suit's parts: a bone, and from its joint (m, the suit's own
/// axes: x to its right arm, y up, z forward).
const MARKS: [(Part, Bone, Vec3); Part::COUNT] = [
    (Part::Head, Bone::Head, Vec3::new(0.0, 0.8, 0.9)),
    (Part::Torso, Bone::Chest, Vec3::new(0.0, 1.0, 1.6)),
    (Part::ArmL, Bone::ForearmL, Vec3::new(0.0, -0.8, 0.5)),
    (Part::ArmR, Bone::ForearmR, Vec3::new(0.0, -0.8, 0.5)),
    (Part::Legs, Bone::ShinL, Vec3::new(0.0, -1.5, 0.6)),
    (Part::Backpack, Bone::Backpack, Vec3::new(2.4, 1.8, 0.0)),
];

/// While the suit's console is open: tells the page where each of the suit's parts is on the screen
/// (shares of the window, from its top left), for the console's tags to point at (`bcUi.marks`).
pub fn mark_parts(
    refit: Res<RefitView>,
    scene: Option<Res<crate::hangar::BayScene>>,
    visuals: Query<&crate::suits_vis::SuitVisual>,
    at: Query<&GlobalTransform>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut last: Local<[Vec2; Part::COUNT]>,
) {
    if !refit.0.on {
        return;
    }
    let Some(v) = scene.and_then(|s| visuals.get(s.suit).ok()) else { return };
    let Ok((camera, eye)) = cam.single() else { return };
    let mut now = *last;
    for (k, (_, bone, off)) in MARKS.iter().enumerate() {
        if let Ok(b) = at.get(v.bones[bone.index()])
            && let Some(p) = camera.world_to_ndc(eye, b.transform_point(*off))
        {
            now[k] = Vec2::new(p.x + 1.0, 1.0 - p.y) / 2.0;
        }
    }
    // (Half a pixel of a wide window.)
    if now.iter().zip(last.iter()).all(|(a, b)| a.distance(*b) < 3e-4) {
        return;
    }
    *last = now;
    let marks: std::collections::BTreeMap<&str, [f32; 2]> =
        MARKS.iter().zip(now).map(|((p, ..), at)| (bc_econ::item::part_slug(*p), at.to_array())).collect();
    crate::page::call_ui("marks", &crate::page::to_js(&marks));
}

/// The camera at the pilot's eyes (or where a sequence puts it), after the chase camera has had
/// its turn. In the bay, with the suit's console open on its tab, it stands off the suit instead.
#[allow(clippy::too_many_arguments)]
pub fn onfoot_camera(
    me: Res<OnFoot>,
    indoors: Res<Indoors>,
    prefs: Res<ViewPrefs>,
    ui: Res<Ui>,
    cmds: Res<UiCmds>,
    time: Res<Time>,
    mut refit: ResMut<RefitView>,
    mut cam: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    for cmd in &cmds.0 {
        if let UiCmd::SuitView { on, yaw, zoom } = *cmd {
            refit.0.set(on, yaw, zoom);
        }
    }
    // Only while a terminal of the bay's is open, walking in the bay (the page says which tab).
    if !matches!(ui.panel, Panel::Terminal(_))
        || me.deck.is_some()
        || me.town.is_some()
        || me.seq != Seq::Walking
    {
        refit.0.on = false;
    }
    refit.0.step(time.delta_secs());
    let Ok((mut tf, mut projection)) = cam.single_mut() else { return };
    // Walls come close on foot (in the town, a little less close: it's seen for kilometres).
    let near = match (me.town.is_some(), indoors.0) {
        (true, true) => 0.15,
        (false, true) => 0.05,
        _ => 0.5,
    };
    let fov = prefs.fov.clamp(40.0, 120.0);
    let in_bay = me.deck.is_none() && me.town.is_none();
    let fov = if in_bay { refit.0.blended((Vec3::ZERO, Vec3::Z), fov).2 } else { fov };
    if let Projection::Perspective(p) = &mut *projection {
        if p.near != near {
            p.near = near;
        }
        if indoors.0 {
            p.fov = fov.to_radians();
        }
    }
    if !indoors.0 {
        return;
    }
    let now = now_s();
    let down = lying(&me, now);
    // In the ring's town: the town is drawn in the frame upright where the pilot is (`town.rs`).
    if let Some(t) = &me.town {
        let (eye, look) = t.view();
        let (dropped, up) = if t.drive.is_none() { laid(look, Vec3::Y, down) } else { (Vec3::ZERO, Vec3::Y) };
        *tf = Transform::from_translation(eye + dropped).looking_to(look, up);
        return;
    }
    // On the base's deck: drawn round the pilot, upright to its floor (`base::frame`).
    if let Some(d) = &me.deck {
        let (eye, look, up) = d.view();
        let (dropped, up) = laid(look, up, down);
        let eye = eye + dropped;
        let f = crate::base::frame(d.feet().s);
        *tf = Transform::from_translation(f.transform_point(eye))
            .looking_to(f.rotation * look, f.rotation * up);
        return;
    }
    let (eye, at, _) = refit.0.blended(me.view(now), 0.0);
    *tf = Transform::from_translation(BAY_ORIGIN + eye).looking_at(BAY_ORIGIN + at, Vec3::Y);
}

/// On foot, for the E2E tests: where the pilot is and what they could use.
pub fn publish_onfoot(
    me: Res<OnFoot>,
    ui: Res<Ui>,
    settings: Res<SettingsRes>,
    game: NonSend<GameClient>,
    mut dev: ResMut<DevStatus>,
) {
    let g = game.borrow();
    let h = &g.core.hangar;
    dev.set("place", ui.place);
    // The objectives done (a bit per `bc_client_core::objectives::Objective`).
    dev.set("objectives_done", settings.0.objectives_done);
    dev.set("seq", me.seq.name());
    dev.set("focus", me.focus.map_or("", Spot::slug));
    dev.set("terminal", ui.terminal_tab());
    dev.set("walking_to", me.guide.is_some());
    let f = me.walker.feet;
    dev.set("feet", format!("{:.1},{:.1},{:.1}", f.x, f.y, f.z));
    // The people in view (on Bay Row, or in the town): how many, their
    // names, and where each is ("name@x,s,h", `;` between them).
    let people = g.core.people(now_s());
    dev.set("people", people.len() as u32);
    dev.set("people_names", people.iter().map(|(_, n, _)| *n).collect::<Vec<_>>().join(","));
    let where_ = people.iter().map(|(_, n, p)| format!("{n}@{:.1},{:.1},{:.1}", p.x, p.s, p.h));
    dev.set("people_at", where_.collect::<Vec<_>>().join(";"));
    // Out on Bay Row: where on the base's deck (along the axis, round it, up), being walked, and
    // their airlock's door at hand.
    match &me.deck {
        Some(d) => {
            let at = d.feet();
            dev.set("deck_feet", format!("{:.1},{:.1},{:.1}", at.x, at.s, at.h));
            dev.set("deck_walking_to", d.guide.is_some());
            if me.seq == Seq::Walking {
                dev.set("focus", if d.at_door { "airlock" } else { "" });
            }
        }
        None => {
            dev.set("deck_feet", "");
            dev.set("deck_walking_to", false);
        }
    }
    // On foot, a fight (`bc_client_core::brawl`): their health (-1: not told yet), whether they're
    // down, who a blow would land on and who E would help up (their names).
    dev.set("foot_hp", h.hurt.as_ref().map_or(-1.0, |x| f64::from(x.hp)));
    dev.set("foot_down", h.hurt.as_ref().is_some_and(|x| x.down()));
    let name_of = |id: Option<u16>| id.and_then(|id| h.people.get(&id)).cloned().unwrap_or_default();
    dev.set("foot_target", name_of(me.brawl.target));
    dev.set("foot_help", name_of(me.brawl.help));
    // In the ring's town: where on its floor (across the ring, round it, up), the district, being
    // walked, a lift's door or a car at hand, and at the wheel how fast.
    match &me.town {
        Some(t) => {
            let at = t.feet();
            dev.set("town_feet", format!("{:.1},{:.1},{:.1}", at.x, at.s, at.h));
            dev.set("town_walking_to", t.guide.is_some());
            dev.set("town_district", town_foot::district_at(at.s).1);
            dev.set("town_driving", t.drive.is_some());
            dev.set("town_speed", t.drive.map_or(0.0, |v| f64::from(v.speed)));
            dev.set("town_heat", u32::from(t.heat));
            dev.set("town_held", t.traffic.held() as u32);
            dev.set("town_jack", t.jack.is_some());
            dev.set("town_hail", t.hail.is_some());
            // The lift whose square the fare aboard asked for (-1: none).
            dev.set("town_fare", h.fare.map_or(-1.0, |(to, _)| f64::from(to)));
            dev.set("town_watch", t.pursuit.units.len() as u32);
            // The town's people out of its crowd round them, and how many of those are running.
            dev.set("town_loose", t.loose.people.len() as u32);
            dev.set("town_scared", t.loose.people.iter().filter(|d| d.scared).count() as u32);
            if me.seq == Seq::Walking {
                let focus = if t.lift.is_some() {
                    "lift"
                } else if t.car.is_some() {
                    "car"
                } else {
                    ""
                };
                dev.set("focus", focus);
            }
        }
        None => {
            dev.set("town_feet", "");
            dev.set("town_walking_to", false);
            dev.set("town_district", "");
            dev.set("town_driving", false);
            dev.set("town_speed", 0.0);
            dev.set("town_heat", 0u32);
            dev.set("town_hail", false);
            dev.set("town_fare", -1.0);
            dev.set("town_watch", 0u32);
        }
    }
    dev.set("hangar_credits", h.credits() as f64);
    dev.set("hangar_version", h.version as f64);
    let (bay, line) = match h.view.as_ref().map(|v| &v.bay) {
        Some(Bay::Docked { suit }) => ("docked", suit.line.slug()),
        Some(Bay::Out { suit }) => ("out", suit.line.slug()),
        Some(Bay::Empty) => ("empty", ""),
        None => ("", ""),
    };
    dev.set("bay", bay);
    dev.set("bay_line", line);
    // The pilot's bay on the ring, by number: their suit launches out of its door.
    dev.set("bay_no", u32::from(h.bay));
    // What's broken inside the suit in the bay, and what it carries.
    let suit = h.view.as_ref().and_then(|v| match &v.bay {
        Bay::Docked { suit } | Bay::Out { suit } => Some(suit),
        Bay::Empty => None,
    });
    dev.set("bay_faults", suit.map_or(0, |s| s.faults.count() as u32));
    dev.set("bay_modules", suit.map_or(0, |s| s.modules.iter().flatten().count() as u32));
    dev.set("jobs", h.view.as_ref().map_or(0, |v| v.jobs.len() as u32));
    dev.set("orders", h.market.as_ref().map_or(0, |m| m.orders.len() as u32));
}
