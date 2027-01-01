//! Objectives: what a pilot can set out to do in the town, the bay and the sector. The HUD shows one
//! at a time with a waypoint to fly to (◆), and the map (M) lists them all. A new pilot's are the
//! first hour (`docs/NOW.md`): a car and a fare in the ring's town, up the spoke to the suit, its
//! rifle put on it, out to down a drone, and home to be paid for it. Then the rest: standing with the
//! colony at the bay's terminals, land on the resource satellite and hide in its well, mine ore, bring
//! it home and sell it, reach Hermit, down five drones and one of the Almagest's aces, and make
//! siderium.
//!
//! They can be done in any order: each is checked every frame, and what's done is kept with the
//! settings (a bit per [`Objective`], and how many drones the pilot has downed), so it carries over
//! from one visit to the next in the same browser. Which one the HUD shows depends on where the
//! pilot is ([`Here`]): flying, the first not done that's done in space (so a pilot who launches
//! first is never pulled home while one is open); on foot, the first not done in the rules' order,
//! passing over one in space the pilot has flown past. Each has a [`Realm`], where it's done, and
//! its how-line begins with the way there from where the pilot is ([`Objective::how_from`]).
//!
//! Everything they're checked against is what the client already knows: where the suit stands and
//! what it holds, its cover, the dock's flag and its kills, and the server's word on the hangar and
//! the Charter Board. None of it is a reward: bounties and sales are the server's, as ever. These
//! point the way to them.

use crate::bay::Spot;
use crate::nav::Place;
use bc_proto::FrameId;
use bc_sim::bodies::Body;
use bc_sim::content::aces::ACES;
use bc_sim::content::landmarks::LANDMARKS;
use bc_sim::content::salvage::{DOCK_CENTER, bounty};
use bc_sim::field::FIELD_CENTER;
use glam::Vec3;

use crate::ClientCore;

/// Ore in the hold that counts as having mined, kg.
pub const MINE_KG: u32 = 200;
/// Drones downed that make a name (and the Almagest's aces are next).
pub const FIVE_DRONES: u32 = 5;
/// A rock this big (its smallest half-axis, m) is the miner's waypoint: it can be landed on, and
/// holds tonnes.
const BIG_ROCK: f32 = 10.0;

/// One objective. Its bit in the done set is its discriminant, kept in players' browsers: a number
/// never moves, and a retired one's (7, 8, 10-12, 15, 17) is never used again. New ones go at the
/// end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Objective {
    /// Land on the resource satellite (the first landmark).
    LandStation = 0,
    /// Hide in its well.
    Hide = 1,
    /// Mine [`MINE_KG`] of ore.
    Mine = 2,
    /// Bring it to the dock (survival: home; arcade: sell it).
    Deliver = 3,
    /// Down a drone.
    Bounty = 4,
    /// Land on Hermit (the second landmark).
    Hermit = 5,
    /// Down [`FIVE_DRONES`] drones.
    FiveDrones = 6,
    /// Sell something on the Exchange.
    Sell = 9,
    /// Earn standing with the colony: deliver to its contracts or its great works.
    Standing = 13,
    /// Arm the bay's suit: every weapon its frame carries fitted (the worn Argo an Arrival is handed
    /// has its beam rifle in the stores, not on it).
    Arm = 14,
    /// Down one of the Almagest's aces (the Charter Board's count).
    AlmagestAce = 16,
    /// Make siderium (or have it in the making) at the colony's zero-G foundry.
    Siderium = 18,
    /// Take a car in the ring's town (`docs/FREE_ROAM.md`: a new pilot's first hour is the street).
    TakeACar = 19,
    /// Carry a fare from one lift's square to another's, and set them down there.
    CarryAFare = 20,
    /// Ride a spoke's lift up from the town to the bay, where the suit stands.
    UpToYourSuit = 21,
    /// Come home from a sortie that earned a bounty, and be paid it.
    GetPaid = 22,
    /// Paid for one, have the suit in the bay as sound as it launched (the bay's crew mend it).
    Mend = 23,
}

/// Where an objective is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Realm {
    /// Flying in the sector.
    Space,
    /// On foot in the pilot's own bay.
    Bay,
    /// On foot or at the wheel in the ring's town.
    Town,
}

/// Where the pilot is, for the objectives: flying (or not yet anywhere), on foot in their bay, out
/// on Bay Row (the base's deck), or down in the ring's town (`docs/FREE_ROAM.md`: where a new pilot
/// wakes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Here {
    #[default]
    Space,
    Bay,
    Deck,
    Town,
}

/// Where an objective's waypoint is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waypoint {
    Landmark(u8),
    /// A landmark's hide spot.
    HideSpot(u8, u8),
    /// The nearest big rock.
    Rock,
    Dock,
    /// The nearest drone in sight, else their patrols over the field.
    Drones,
    /// The nearest of the Almagest's aces in sight (by its name on the roster), else as [`Waypoint::Drones`].
    Ace,
}

impl Objective {
    pub const ALL: [Objective; 17] = [
        Objective::LandStation,
        Objective::Hide,
        Objective::Mine,
        Objective::Deliver,
        Objective::Bounty,
        Objective::Hermit,
        Objective::FiveDrones,
        Objective::Sell,
        Objective::Standing,
        Objective::Arm,
        Objective::AlmagestAce,
        Objective::Siderium,
        Objective::TakeACar,
        Objective::CarryAFare,
        Objective::UpToYourSuit,
        Objective::GetPaid,
        Objective::Mend,
    ];

    /// Survival's order. The first hour: the street a new pilot wakes in (`docs/FREE_ROAM.md`), a car,
    /// a fare, and up the spoke to the suit; its rifle on it, a drone down (the scout off the dock:
    /// `bc_sim::sim::scouts`), and home, paid, the suit mended for the next. Then standing at the bay's terminals, out to mine,
    /// the ore brought home and sold; then the patrols and their aces.
    const SURVIVAL: [Objective; 17] = [
        Objective::TakeACar,
        Objective::CarryAFare,
        Objective::UpToYourSuit,
        Objective::Arm,
        Objective::Bounty,
        Objective::GetPaid,
        Objective::Mend,
        Objective::Standing,
        Objective::LandStation,
        Objective::Hide,
        Objective::Mine,
        Objective::Deliver,
        Objective::Sell,
        Objective::Hermit,
        Objective::FiveDrones,
        Objective::AlmagestAce,
        Objective::Siderium,
    ];
    /// Arcade's: a pilot launches by the field, in whatever suit they like, among the drones (and
    /// what's the bay's or the town's doesn't show).
    const ARCADE: [Objective; 17] = [
        Objective::Bounty,
        Objective::Mine,
        Objective::Deliver,
        Objective::LandStation,
        Objective::Hide,
        Objective::Hermit,
        Objective::FiveDrones,
        Objective::Sell,
        Objective::Standing,
        Objective::Arm,
        Objective::AlmagestAce,
        Objective::Siderium,
        Objective::TakeACar,
        Objective::CarryAFare,
        Objective::UpToYourSuit,
        Objective::GetPaid,
        Objective::Mend,
    ];

    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    /// In the order the rules show them.
    pub fn order(survival: bool) -> &'static [Objective; 17] {
        if survival { &Self::SURVIVAL } else { &Self::ARCADE }
    }

    /// Whether the sector has what it needs (a landmark, rocks, a hangar, the town).
    pub fn available(self, i: &ObjectiveInput) -> bool {
        match self {
            Objective::LandStation | Objective::Hide => i.landmarks >= 1,
            Objective::Hermit => i.landmarks >= 2,
            Objective::Mine => i.rocks,
            Objective::Sell
            | Objective::Standing
            | Objective::Arm
            | Objective::AlmagestAce
            | Objective::Siderium
            | Objective::TakeACar
            | Objective::CarryAFare
            | Objective::UpToYourSuit
            | Objective::GetPaid
            | Objective::Mend => i.survival,
            Objective::Deliver | Objective::Bounty | Objective::FiveDrones => true,
        }
    }

    /// Where it's done.
    pub fn realm(self) -> Realm {
        match self {
            Objective::LandStation
            | Objective::Hide
            | Objective::Mine
            | Objective::Deliver
            | Objective::Bounty
            | Objective::Hermit
            | Objective::FiveDrones
            | Objective::AlmagestAce
            | Objective::GetPaid => Realm::Space,
            Objective::Sell
            | Objective::Standing
            | Objective::Arm
            | Objective::Siderium
            | Objective::Mend => Realm::Bay,
            Objective::TakeACar | Objective::CarryAFare | Objective::UpToYourSuit => Realm::Town,
        }
    }

    /// The HUD's line: terse, all caps.
    pub fn title(self, survival: bool) -> String {
        let station = LANDMARKS[0].name;
        match self {
            Objective::LandStation => format!("LAND ON {station}"),
            Objective::Hide => format!("HIDE IN THE {}", LANDMARKS[0].hides[0].name),
            Objective::Mine => format!("MINE {MINE_KG} KG OF ORE"),
            Objective::Deliver if survival => "BRING THE ORE HOME".into(),
            Objective::Deliver => "SELL ORE AT THE DOCK".into(),
            Objective::Bounty => format!("DOWN A {}", drone().to_uppercase()),
            Objective::Hermit => format!("LAND ON {}", LANDMARKS[1].name),
            Objective::FiveDrones => format!("DOWN {FIVE_DRONES} {}S", drone().to_uppercase()),
            Objective::Sell => "SELL ON THE EXCHANGE".into(),
            Objective::Standing => "EARN STANDING WITH THE COLONY".into(),
            Objective::Arm => "ARM YOUR SUIT".into(),
            Objective::AlmagestAce => "DOWN ONE OF THE ALMAGEST'S ACES".into(),
            Objective::Siderium => "MAKE SIDERIUM".into(),
            Objective::TakeACar => "TAKE A CAR".into(),
            Objective::CarryAFare => "CARRY A FARE".into(),
            Objective::UpToYourSuit => "GO UP TO YOUR SUIT".into(),
            Objective::GetPaid => "COME HOME AND GET PAID".into(),
            Objective::Mend => "MEND YOUR SUIT".into(),
        }
    }

    /// How to go about it: one plain line, under survival or arcade rules.
    pub fn how(self, survival: bool) -> String {
        let station = LANDMARKS[0].name;
        match self {
            Objective::LandStation => {
                format!("Fly to {station}. L arms the grip: come in slow and close, and it lands you.")
            }
            Objective::Hide => format!(
                "Land in the bowl in {station}'s aft face, then crouch (C) and keep still until sensors lose you."
            ),
            Objective::Mine => {
                "Strike a rock with your blade (F), grab the ore that comes off (G) and stow it (B).".into()
            }
            Objective::Deliver if survival => {
                "Come to rest inside the dock's ring of lights and press Enter: the ore goes to your stores."
                    .into()
            }
            Objective::Deliver => {
                "Come into the dock's ring of lights under 25 m/s: it buys your hold.".into()
            }
            Objective::Bounty if survival => format!(
                "One is watching the dock, alone, out ahead of your bay's doors: slow, and a poor shot. Get close. It's {} CR, and {} more for your first.",
                bounty(FrameId::Corvus),
                bc_econ::item::thousands(bc_econ::hangar::FIRST_DRONE_CR)
            ),
            Objective::Bounty => format!(
                "The Consortium's {}s patrol over the field. The Charter Board pays a bounty for each.",
                drone()
            ),
            Objective::Hermit => format!(
                "The big asteroid, 15 km out past the field. Its craters hide a suit: {}.",
                LANDMARKS[1].hides.iter().map(|h| h.name).collect::<Vec<_>>().join(", ")
            ),
            Objective::FiveDrones => {
                "They patrol over the field, past the colony, in fours: take one that's strayed. Every one is a bounty paid. Five, and the Almagest's aces are next."
                    .into()
            }
            Objective::Sell => {
                "At your bay's terminals, the EXCHANGE tab: sell what you brought home to the colony's desk or to another pilot."
                    .into()
            }
            // What the works still need is the board's to say: the colony's needs are met in time,
            // and once the charter's signed its works are done.
            Objective::Standing => {
                "At your bay's terminals, the CHARTER tab: deliver to a contract or a great work (while one is short of steel, the 200 kg you came with will do). Paid over its value, and in standing."
                    .into()
            }
            Objective::Arm => format!(
                "Your {}'s beam rifle is in your stores, not on it, and a drone wants more than the cannon. E at the suit's console, at its feet, and FIT IT.",
                argo()
            ),
            Objective::AlmagestAce => format!(
                "One flies among the {}s at a time, its callsign on your lock (Y), its ◆ on your HUD. The Charter Board pays its bounty; or, on your terms, the tugs bring its wreck home.",
                drone()
            ),
            Objective::Siderium => {
                "Only the colony's zero-G foundry makes it, from titanium alloy and exotics, for a fee: queue it at your bay's fabricator. Exotics are in the field's rarest rocks."
                    .into()
            }
            Objective::TakeACar => {
                "Cabs are the colony's, and anyone's to drive: walk up to one in the rank, and E takes it. Any other car is somebody's, and the Watch minds."
                    .into()
            }
            Objective::CarryAFare => {
                "Somebody at the kerb with an arm up wants a ride: pull in beside them and stop, and F takes them. Follow the ◆ to their square, and F sets them down by its lift."
                    .into()
            }
            Objective::UpToYourSuit => format!(
                "Your {} stands in your bay, up the spoke: worn, but yours. Follow the ◆ to the lift's door, and E rides up.",
                argo()
            ),
            Objective::Mend => {
                "E at the suit's console, at its feet, and M: the crew put it back as it launched, for what the debrief says was done to it."
                    .into()
            }
            Objective::GetPaid => {
                "The Board pays as you dock: N flies you to it, the ◆. At rest inside its ring of lights, press Enter."
                    .into()
            }
        }
    }

    /// The panel's how-line from where the pilot is: [`Objective::how`] where it's done, else the way
    /// there first.
    pub fn how_from(self, survival: bool, here: Here) -> String {
        let first = match (self.realm(), here) {
            (Realm::Space, Here::Space) | (Realm::Bay, Here::Bay) | (Realm::Town, Here::Town) => {
                return self.how(survival);
            }
            (Realm::Town, Here::Bay) => "Down to the town first: Q at your airlock rides a spoke's lift. ",
            (Realm::Town, Here::Space) => {
                "Home first: dock at the ◆, and Q at your bay's airlock rides a spoke's lift down to the town. "
            }
            (Realm::Town, Here::Deck) => {
                "Back into your bay (E at its airlock's door), and Q at its airlock rides a spoke's lift down. "
            }
            (Realm::Space, Here::Bay) => "Up the stairs: E at the cockpit's hatch launches. ",
            (Realm::Bay, Here::Deck) => "Back into your bay first: E at its airlock's door. ",
            (Realm::Space, Here::Deck) => {
                "Back into your bay (E at its airlock's door), and launch from its cockpit. "
            }
            // Down in the ring's town: everything else is up the spoke, from the bay.
            (Realm::Bay, Here::Town) => {
                "Up to your bay first: E at a spoke lift's door (Hub Gate's stands over the boulevard). "
            }
            (Realm::Space, Here::Town) => {
                "Up to your bay (E at a spoke lift's door: Hub Gate's stands over the boulevard), and launch from its cockpit. "
            }
            (Realm::Bay, Here::Space) => "Home first: dock at the ◆. ",
        };
        format!("{first}{}", self.how(survival))
    }

    /// Which of the bay's places leads on with it: where it's done, or the way there (the cockpit for
    /// what's done in space, the airlock for the town).
    pub fn spot(self) -> Spot {
        match (self.realm(), self) {
            (Realm::Space, _) => Spot::Cockpit,
            (Realm::Town, _) => Spot::Airlock,
            (Realm::Bay, Objective::Arm | Objective::Mend) => Spot::Suit,
            (Realm::Bay, Objective::Siderium) => Spot::Fabricator,
            // (The Charter Board's contracts are a tab away.)
            (Realm::Bay, _) => Spot::Exchange,
        }
    }

    pub fn waypoint(self) -> Waypoint {
        match self {
            Objective::LandStation => Waypoint::Landmark(0),
            Objective::Hide => Waypoint::HideSpot(0, 0),
            Objective::Mine => Waypoint::Rock,
            Objective::Deliver
            | Objective::Sell
            | Objective::Standing
            | Objective::Arm
            | Objective::Siderium
            | Objective::TakeACar
            | Objective::CarryAFare
            | Objective::UpToYourSuit
            | Objective::GetPaid
            | Objective::Mend => Waypoint::Dock,
            Objective::Bounty | Objective::FiveDrones => Waypoint::Drones,
            Objective::AlmagestAce => Waypoint::Ace,
            Objective::Hermit => Waypoint::Landmark(1),
        }
    }

    /// How far along it is, for those that count: (so far, of).
    pub fn progress(self, i: &ObjectiveInput, downed: u32) -> Option<(u32, u32)> {
        match self {
            Objective::Mine => Some((i.cargo_kg.min(MINE_KG), MINE_KG)),
            Objective::FiveDrones => Some((downed.min(FIVE_DRONES), FIVE_DRONES)),
            _ => None,
        }
    }
}

impl Waypoint {
    /// Where the auto-nav would fly for it, if that's somewhere it goes (a drone isn't, nor whichever
    /// rock is nearest).
    pub fn place(self) -> Option<Place> {
        match self {
            Waypoint::Landmark(k) => Some(Place::Landmark(k)),
            Waypoint::HideSpot(k, s) => Some(Place::HideSpot(k, s)),
            Waypoint::Dock => Some(Place::Dock),
            Waypoint::Rock | Waypoint::Drones | Waypoint::Ace => None,
        }
    }
}

/// What the pilotless suits are called.
fn drone() -> &'static str {
    bc_sim::content::drone_name()
}

/// What the Charter Board's suits (an Arrival's worn one) are called.
fn argo() -> &'static str {
    bc_sim::content::frame_name(FrameId::Argo)
}

/// What the pilot is doing this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct ObjectiveInput {
    /// Survival rules (else arcade).
    pub survival: bool,
    /// Where the pilot is: flying (or not yet anywhere), in their bay, on Bay Row or down in the town.
    pub here: Here,
    /// Flying in the sector, alive.
    pub flying: bool,
    /// How many landmarks the sector has, and whether it has rocks.
    pub landmarks: u8,
    pub rocks: bool,
    /// Standing on landmark `k`.
    pub landed_on: Option<u8>,
    /// Hidden (the server's word) in a hide spot of landmark `k`.
    pub hidden_on: Option<u8>,
    /// In the hold and in hand, kg.
    pub cargo_kg: u32,
    /// Inside the dock's ring (the own state's flag).
    pub docked: bool,
    /// Drones the pilot has downed this session (the world's count).
    pub drone_kills: u32,
    /// Sales filled on the Exchange this session (`HangarState::sales`).
    pub sales: u32,
    /// Standing with the colony (`HangarState::standing`).
    pub standing: bool,
    /// The bay's suit has every weapon it carries fitted (`HangarState::armed`).
    pub armed: bool,
    /// The suit standing in the bay hasn't one of them (`HangarState::unarmed`): another than the one
    /// armed before, or that came home without.
    pub unarmed: bool,
    /// One of the Almagest's aces downed (`HangarState::aces_downed`).
    pub aces: bool,
    /// Siderium in the stores or in the making (`HangarState::smelting`).
    pub smelting: bool,
    /// At the wheel of a car in the ring's town.
    pub driving: bool,
    /// Fares set down and paid (`HangarState::fares`).
    pub fares: u32,
    /// Sorties this session that paid a bounty (`HangarState::bounties`).
    pub bounties: u32,
    /// The suit stands in the bay with nothing for the crew to mend (`HangarState::sound`).
    pub sound: bool,
}

/// What the objectives remember between frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct Objectives {
    /// The session's drone kills already counted.
    kills_seen: u32,
    /// What was aboard last frame (a sale empties the hold the moment the dock's flag comes on).
    last_cargo: u32,
}

impl Objectives {
    /// Steps once a frame: marks what's done in `done` (bits of [`Objective`]) and counts the
    /// drones downed in `downed`. Returns the objective to show ([`Objectives::current`]), or none
    /// once they all are done.
    pub fn step(&mut self, done: &mut u32, downed: &mut u32, i: &ObjectiveInput) -> Option<Objective> {
        // A new session counts from nothing. A kill counts whenever it lands (a missile can bring
        // a drone down after its shooter is).
        if i.drone_kills < self.kills_seen {
            self.kills_seen = 0;
        }
        *downed = downed.saturating_add(i.drone_kills - self.kills_seen);
        self.kills_seen = i.drone_kills;
        // No drone down yet, and the suit to go out in next has no rifle (they lost the one they armed):
        // that comes first again. Without it none of them ever goes down (`bc-econ/tests/first_drone.rs`).
        if i.unarmed && i.here == Here::Bay && *downed == 0 {
            *done &= !Objective::Arm.bit();
        }
        let mut mark = |o: Objective, now: bool| {
            if now {
                *done |= o.bit();
            }
        };
        if i.flying {
            let aboard = i.cargo_kg.max(self.last_cargo);
            mark(Objective::LandStation, i.landed_on == Some(0));
            mark(Objective::Hide, i.hidden_on == Some(0));
            mark(Objective::Mine, i.cargo_kg >= MINE_KG);
            mark(Objective::Deliver, i.docked && aboard > 0);
            mark(Objective::Hermit, i.landed_on == Some(1));
            self.last_cargo = i.cargo_kg;
        } else {
            self.last_cargo = 0;
        }
        // On foot, and the server's word: each whenever it happens.
        mark(Objective::Sell, i.sales > 0);
        mark(Objective::Standing, i.standing);
        mark(Objective::Arm, i.armed);
        mark(Objective::AlmagestAce, i.aces);
        mark(Objective::Siderium, i.smelting);
        mark(Objective::TakeACar, i.driving && i.here == Here::Town);
        mark(Objective::CarryAFare, i.fares > 0);
        mark(Objective::GetPaid, i.bounties > 0);
        // (Only where there's a town to come up from.)
        mark(Objective::UpToYourSuit, i.here == Here::Bay && Objective::UpToYourSuit.available(i));
        if *done & Objective::GetPaid.bit() != 0 && i.sound && i.here == Here::Bay {
            *done |= Objective::Mend.bit();
        }
        if *downed >= 1 {
            *done |= Objective::Bounty.bit();
        }
        if *downed >= FIVE_DRONES {
            *done |= Objective::FiveDrones.bit();
        }
        Self::current(*done, i)
    }

    /// The objective to show, of those not in `done` that the sector has room for. Flying, the
    /// first in the rules' order that's done in space (else the first: its how-line begins with
    /// the way home). On foot, the first in the rules' order, passing over one in space the pilot
    /// has flown past (one done in space comes later in the order): the flight still shows it, and
    /// the chart lists it. The town's wait for the town: anywhere else they show only once nothing
    /// else is open (a pilot who went straight up the spoke isn't sent back down for a car).
    pub fn current(done: u32, i: &ObjectiveInput) -> Option<Objective> {
        let order = Objective::order(i.survival);
        // (Nothing to mend before there's been a sortie to be paid for.)
        let paid = done & Objective::GetPaid.bit() != 0;
        let open = |o: &Objective| done & o.bit() == 0 && o.available(i) && (paid || *o != Objective::Mend);
        let space = |o: &Objective| o.realm() == Realm::Space;
        let elsewhere = |o: &Objective| o.realm() == Realm::Town && i.here != Here::Town;
        let shown = match i.here {
            Here::Space => order
                .iter()
                .copied()
                .find(|o| open(o) && space(o))
                .or_else(|| order.iter().copied().find(|o| open(o) && !elsewhere(o))),
            Here::Bay | Here::Deck | Here::Town => {
                let flown_past =
                    |k: usize| order[k + 1..].iter().any(|later| space(later) && done & later.bit() != 0);
                order
                    .iter()
                    .enumerate()
                    .find(|&(k, o)| open(o) && !(space(o) && flown_past(k)) && !elsewhere(o))
                    .map(|(_, o)| *o)
            }
        };
        shown.or_else(|| order.iter().copied().find(|o| open(o) && elsewhere(o)))
    }
}

/// Where `w` is at render tick `t`, for a suit at `from`: its point, and its name for the marker.
pub fn waypoint_at(core: &ClientCore, w: Waypoint, from: Vec3, t: f64) -> Option<(Vec3, String)> {
    let bodies = &core.world.bodies;
    match w {
        Waypoint::Landmark(k) => {
            let def = bodies.landmarks().get(usize::from(k))?;
            Some((bodies.pose_at(Body::Landmark(k), t)?.pos, def.name.to_string()))
        }
        Waypoint::HideSpot(k, s) => {
            let spot = bodies.landmarks().get(usize::from(k))?.hides.get(usize::from(s))?;
            Some((bodies.pose_at(Body::Landmark(k), t)?.to_world(spot.center), spot.name.to_string()))
        }
        Waypoint::Rock => {
            let field = &bodies.field;
            field
                .rocks()
                .iter()
                .enumerate()
                .filter(|(i, r)| !field.is_dead(*i) && r.axes.min_element() >= BIG_ROCK)
                .min_by(|a, b| a.1.pos.distance_squared(from).total_cmp(&b.1.pos.distance_squared(from)))
                .map(|(_, r)| (r.pos, "ROCK".to_string()))
        }
        Waypoint::Dock => Some((DOCK_CENTER, "DOCK".to_string())),
        Waypoint::Drones => {
            let world = &core.world;
            let near = world
                .entities
                .iter()
                .flatten()
                .filter(|tr| {
                    let e = &tr.latest;
                    e.pilot == bc_proto::PilotKind::Drone
                        && e.faction != core.cfg.faction
                        && e.flags & bc_proto::snapshot::ent_flags::WRECK == 0
                })
                .map(|tr| tr.sample(t, &world.bodies).pos)
                .min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from)));
            Some(match near {
                Some(p) => (p, drone().to_uppercase()),
                None => (FIELD_CENTER, "PATROLS".to_string()),
            })
        }
        // An ace is a drone the roster names as one of the Almagest's (as `bc-server/tests/aces.rs` tells
        // them); with none in sight, the drones.
        Waypoint::Ace => {
            let world = &core.world;
            let ace = world
                .entities
                .iter()
                .flatten()
                .filter_map(|tr| {
                    let e = &tr.latest;
                    if e.pilot != bc_proto::PilotKind::Drone
                        || e.flags & bc_proto::snapshot::ent_flags::WRECK != 0
                    {
                        return None;
                    }
                    let (name, _) = world.roster.get(&e.slot)?;
                    let ace = ACES.iter().find(|a| a.name == name.as_str())?;
                    Some((tr.sample(t, &world.bodies).pos, ace.name))
                })
                .min_by(|a, b| a.0.distance_squared(from).total_cmp(&b.0.distance_squared(from)));
            match ace {
                Some((p, name)) => Some((p, name.to_string())),
                None => waypoint_at(core, Waypoint::Drones, from, t),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flying(survival: bool) -> ObjectiveInput {
        ObjectiveInput { survival, flying: true, landmarks: 2, rocks: true, ..Default::default() }
    }

    /// On foot in the bay.
    fn in_bay(i: ObjectiveInput) -> ObjectiveInput {
        ObjectiveInput { flying: false, here: Here::Bay, ..i }
    }

    fn bits(os: &[Objective]) -> u32 {
        os.iter().fold(0, |a, o| a | o.bit())
    }

    /// The first hour, waking to paid.
    const HOUR: [Objective; 7] = [
        Objective::TakeACar,
        Objective::CarryAFare,
        Objective::UpToYourSuit,
        Objective::Arm,
        Objective::Bounty,
        Objective::GetPaid,
        Objective::Mend,
    ];

    #[test]
    fn every_objective_has_its_bit_and_both_orders_list_them_all() {
        let all = bits(&Objective::ALL);
        assert_eq!(all.count_ones() as usize, Objective::ALL.len());
        // The bits never move: old settings keep their meanings (the retired city's are left empty).
        let kept: Vec<u32> = Objective::ALL.iter().map(|o| o.bit().trailing_zeros()).collect();
        assert_eq!(kept, [0, 1, 2, 3, 4, 5, 6, 9, 13, 14, 16, 18, 19, 20, 21, 22, 23]);
        for survival in [true, false] {
            let order = Objective::order(survival);
            assert_eq!(bits(order), all);
            for o in order {
                assert!(!o.title(survival).is_empty() && !o.how(survival).is_empty());
                assert_eq!(o.title(survival), o.title(survival).to_uppercase(), "the HUD is all caps");
            }
        }
        assert_eq!(
            Objective::FiveDrones.title(true),
            format!("DOWN 5 {}S", bc_sim::content::drone_name().to_uppercase())
        );
    }

    #[test]
    fn the_first_not_done_shows_and_any_can_be_done_first() {
        let (mut o, mut done, mut downed) = (Objectives::default(), bits(&HOUR), 0u32);
        let i = flying(true);
        assert_eq!(o.step(&mut done, &mut downed, &i), Some(Objective::LandStation));
        // Hiding first counts, though landing is still the one shown.
        let hid = ObjectiveInput { hidden_on: Some(0), ..i };
        assert_eq!(o.step(&mut done, &mut downed, &hid), Some(Objective::LandStation));
        assert!(done & Objective::Hide.bit() != 0);
        let landed = ObjectiveInput { landed_on: Some(0), ..i };
        assert_eq!(o.step(&mut done, &mut downed, &landed), Some(Objective::Mine));
        // Hidden on Hermit isn't the station's well.
        let mut d2 = 0;
        o.step(&mut d2, &mut downed, &ObjectiveInput { hidden_on: Some(1), ..i });
        assert_eq!(d2 & Objective::Hide.bit(), 0);
    }

    #[test]
    fn mining_then_a_sale_at_the_dock_counts_though_the_hold_empties_at_once() {
        let (mut o, mut done, mut downed) = (Objectives::default(), 0u32, 0u32);
        let i = flying(false);
        o.step(&mut done, &mut downed, &ObjectiveInput { cargo_kg: 150, ..i });
        assert_eq!(done & Objective::Mine.bit(), 0, "150 kg isn't 200");
        assert_eq!(Objective::Mine.progress(&ObjectiveInput { cargo_kg: 150, ..i }, 0), Some((150, MINE_KG)));
        o.step(&mut done, &mut downed, &ObjectiveInput { cargo_kg: 240, ..i });
        assert!(done & Objective::Mine.bit() != 0);
        // The dock's flag comes on with the hold already sold.
        o.step(&mut done, &mut downed, &ObjectiveInput { docked: true, ..i });
        assert!(done & Objective::Deliver.bit() != 0);
        // An empty-handed visit doesn't.
        let (mut o, mut done) = (Objectives::default(), 0u32);
        o.step(&mut done, &mut downed, &i);
        o.step(&mut done, &mut downed, &ObjectiveInput { docked: true, ..i });
        assert_eq!(done & Objective::Deliver.bit(), 0);
    }

    /// A pilot who launches first is never pulled home while there's something to do out there;
    /// once there isn't, the first left begins with the way home.
    #[test]
    fn a_pilot_flying_first_is_never_pulled_home_while_a_space_objective_is_open() {
        let (mut o, mut done, mut downed) = (Objectives::default(), 0u32, 0u32);
        let i = flying(true);
        assert_eq!(o.step(&mut done, &mut downed, &i), Some(Objective::Bounty));
        for space in Objective::order(true).iter().filter(|o| o.realm() == Realm::Space) {
            assert_eq!(Objectives::current(done, &i), Some(*space));
            done |= space.bit();
        }
        assert_eq!(Objectives::current(done, &i), Some(Objective::Arm));
        let ready = done | bits(&[Objective::Arm, Objective::Mend]);
        assert_eq!(Objectives::current(ready, &i), Some(Objective::Standing));
        assert!(Objective::Standing.how_from(true, Here::Space).starts_with("Home first: dock at the ◆. "));
    }

    /// One in space skipped (Hide, after Mine): on foot it's passed over for what's next; the
    /// flight still shows it.
    #[test]
    fn a_space_objective_flown_past_waits_for_the_flight() {
        let foot = bits(&HOUR) | Objective::Standing.bit();
        let done = foot | bits(&[Objective::LandStation, Objective::Mine, Objective::Deliver]);
        let i = flying(true);
        assert_eq!(Objectives::current(done, &in_bay(i)), Some(Objective::Sell));
        assert_eq!(Objectives::current(done, &i), Some(Objective::Hide));
        // Not flown past (nothing later in space done): on foot, it's still next.
        let landed = foot | Objective::LandStation.bit();
        assert_eq!(Objectives::current(landed, &in_bay(i)), Some(Objective::Hide));
    }

    /// Each of the server's own is done by its own input, and by nothing else.
    #[test]
    fn each_of_the_servers_is_marked_by_its_own_input_alone() {
        for base in [ObjectiveInput { here: Here::Deck, ..in_bay(flying(true)) }, flying(true)] {
            let (mut o, mut done, mut downed) = (Objectives::default(), 0u32, 0u32);
            o.step(&mut done, &mut downed, &base);
            assert_eq!(done, 0, "nothing's done by being there");
            for (want, i) in [
                (Objective::Sell, ObjectiveInput { sales: 1, ..base }),
                (Objective::Standing, ObjectiveInput { standing: true, ..base }),
                (Objective::Arm, ObjectiveInput { armed: true, ..base }),
                (Objective::AlmagestAce, ObjectiveInput { aces: true, ..base }),
                (Objective::Siderium, ObjectiveInput { smelting: true, ..base }),
                (Objective::CarryAFare, ObjectiveInput { fares: 1, ..base }),
                (Objective::GetPaid, ObjectiveInput { bounties: 1, ..base }),
            ] {
                let (mut o, mut done, mut downed) = (Objectives::default(), 0u32, 0u32);
                o.step(&mut done, &mut downed, &i);
                assert_eq!(done, want.bit(), "{want:?}");
                // Sticky: it stays done once the input's gone.
                o.step(&mut done, &mut downed, &base);
                assert_eq!(done, want.bit(), "{want:?} stays done");
            }
        }
    }

    /// Arcade: there's no hangar and no town, so none of theirs shows; the drones come first.
    #[test]
    fn arcade_has_none_of_the_towns_or_the_bays() {
        let arcade = flying(false);
        for o in Objective::ALL {
            let theirs = matches!(o.realm(), Realm::Bay | Realm::Town)
                || matches!(o, Objective::AlmagestAce | Objective::GetPaid);
            assert_eq!(o.available(&arcade), !theirs, "{o:?}");
            assert!(o.available(&flying(true)), "{o:?}");
        }
        assert_eq!(Objectives::current(0, &arcade), Some(Objective::Bounty));
        assert_eq!(Objective::order(false)[0], Objective::Bounty);
    }

    /// The first hour in its order, from the bay: the rifle on the suit, out to the drone, and home,
    /// paid, and the suit mended (`docs/NOW.md`).
    #[test]
    fn the_first_hour_goes_arm_launch_down_a_drone_home_to_be_paid_and_mended() {
        let (mut o, mut done, mut downed) = (Objectives::default(), bits(&HOUR[..2]), 0u32);
        let (bay, out) = (in_bay(flying(true)), flying(true));
        assert_eq!(o.step(&mut done, &mut downed, &bay), Some(Objective::Arm));
        let armed = |i| ObjectiveInput { armed: true, ..i };
        assert_eq!(o.step(&mut done, &mut downed, &armed(bay)), Some(Objective::Bounty));
        let how = Objective::Bounty.how_from(true, Here::Bay);
        assert!(how.starts_with("Up the stairs: E at the cockpit's hatch launches."), "{how}");
        assert!(how.contains("250 CR"), "{how}");
        assert_eq!(o.step(&mut done, &mut downed, &armed(out)), Some(Objective::Bounty));
        let kill = |i| ObjectiveInput { drone_kills: 1, ..armed(i) };
        assert_eq!(o.step(&mut done, &mut downed, &kill(out)), Some(Objective::GetPaid));
        let paid = ObjectiveInput { bounties: 1, ..kill(bay) };
        // Paid, the suit the worse for it: mended, at its console.
        assert_eq!(o.step(&mut done, &mut downed, &paid), Some(Objective::Mend));
        assert_eq!(Objective::Mend.spot(), Spot::Suit);
        let mended = ObjectiveInput { sound: true, ..paid };
        assert_eq!(o.step(&mut done, &mut downed, &mended), Some(Objective::Standing));
        assert_eq!(done, bits(&HOUR));
        // One who came home without a scratch has nothing to mend.
        let (mut o, mut done, mut downed) = (Objectives::default(), bits(&HOUR[..5]), 1u32);
        assert_eq!(o.step(&mut done, &mut downed, &mended), Some(Objective::Standing));
        // Lost out there before the drone was down: the next suit's rifle comes first again, once.
        let (mut o, mut done, mut downed) = (Objectives::default(), bits(&HOUR[..4]), 0u32);
        let bare = ObjectiveInput { unarmed: true, ..bay };
        assert_eq!(o.step(&mut done, &mut downed, &bare), Some(Objective::Arm));
        assert_eq!(o.step(&mut done, &mut downed, &armed(bay)), Some(Objective::Bounty));
        let (mut o, mut done, mut downed) = (Objectives::default(), bits(&HOUR), 1u32);
        assert_eq!(o.step(&mut done, &mut downed, &bare), Some(Objective::Standing), "their own business");
        // And a sound suit isn't a job done before there's been a payday.
        let (mut o, mut done, mut downed) = (Objectives::default(), bits(&HOUR[..3]), 0u32);
        let fresh = ObjectiveInput { sound: true, ..bay };
        assert_eq!(o.step(&mut done, &mut downed, &fresh), Some(Objective::Arm));
        assert_eq!(done & Objective::Mend.bit(), 0);
    }

    /// After the first hour, on foot in the bay: standing at its terminals, out to mine, and home to
    /// sell.
    #[test]
    fn the_bays_own_come_in_the_order_the_credits_do() {
        let i = flying(true);
        let standing = Objective::Standing.how(true);
        assert!(standing.contains("CHARTER tab"), "{standing}");
        let sell = Objective::Sell.how(true);
        assert!(sell.contains("your bay's terminals"), "{sell}");
        let hour = bits(&HOUR);
        assert_eq!(Objectives::current(hour, &in_bay(i)), Some(Objective::Standing));
        // Flying, home done: out to Hermit, and the patrols.
        let home =
            hour | bits(&[Objective::LandStation, Objective::Hide, Objective::Mine, Objective::Deliver]);
        assert_eq!(Objectives::current(home, &i), Some(Objective::Hermit));
        let arm = Objective::Arm.how(true);
        assert!(arm.contains("in your stores"), "{arm}");
        // On foot, standing earned: out to mine, and home to sell it.
        let standing = Objective::Standing.bit();
        assert_eq!(Objectives::current(hour | standing, &in_bay(i)), Some(Objective::LandStation));
        assert_eq!(Objectives::current(home | standing, &in_bay(i)), Some(Objective::Sell));
        // Out on Bay Row, the way back in comes first.
        let deck = ObjectiveInput { here: Here::Deck, ..in_bay(i) };
        assert_eq!(Objectives::current(bits(&HOUR[..3]), &deck), Some(Objective::Arm));
        assert!(Objective::Arm.how_from(true, Here::Deck).starts_with("Back into your bay first"));
        assert!(Objective::LandStation.how_from(true, Here::Deck).starts_with("Back into your bay ("));
    }

    /// A new pilot wakes in the ring's town (`docs/FREE_ROAM.md`): the street comes first (a car,
    /// a fare), then up the spoke to the suit, then the bay's. A pilot who goes straight up isn't
    /// sent back down; the town's wait for the next time they're there.
    #[test]
    fn a_new_pilot_in_the_town_takes_a_car_and_a_fare_then_goes_up_to_the_suit() {
        let town = ObjectiveInput { flying: false, here: Here::Town, ..flying(true) };
        let (mut o, mut done, mut downed) = (Objectives::default(), 0u32, 0u32);
        assert_eq!(o.step(&mut done, &mut downed, &town), Some(Objective::TakeACar));
        let how = Objective::TakeACar.how_from(true, Here::Town);
        assert!(how.starts_with("Cabs are the colony's"), "{how}");
        let driving = ObjectiveInput { driving: true, ..town };
        assert_eq!(o.step(&mut done, &mut downed, &driving), Some(Objective::CarryAFare));
        let paid = ObjectiveInput { fares: 1, ..driving };
        assert_eq!(o.step(&mut done, &mut downed, &paid), Some(Objective::UpToYourSuit));
        let bay = in_bay(paid);
        assert_eq!(o.step(&mut done, &mut downed, &bay), Some(Objective::Arm));
        assert_eq!(done, bits(&[Objective::TakeACar, Objective::CarryAFare, Objective::UpToYourSuit]));

        // Straight up the spoke: the bay's first, and the town's again once back down.
        let (mut o, mut done, mut downed) = (Objectives::default(), 0u32, 0u32);
        assert_eq!(o.step(&mut done, &mut downed, &in_bay(flying(true))), Some(Objective::Arm));
        assert_eq!(done, Objective::UpToYourSuit.bit());
        assert_eq!(o.step(&mut done, &mut downed, &town), Some(Objective::TakeACar));
        // Driving a car anywhere but the town takes none.
        let (mut o, mut d2, mut downed) = (Objectives::default(), 0u32, 0u32);
        o.step(&mut d2, &mut downed, &ObjectiveInput { driving: true, ..in_bay(flying(true)) });
        assert_eq!(d2 & Objective::TakeACar.bit(), 0);
        // In the bay the town's line begins with the way down.
        let down = Objective::CarryAFare.how_from(true, Here::Bay);
        assert!(down.starts_with("Down to the town first: Q at your airlock"), "{down}");
        // Everything else done: in the bay, the town's are what's left.
        let rest = bits(&Objective::ALL) & !Objective::CarryAFare.bit();
        assert_eq!(Objectives::current(rest, &in_bay(flying(true))), Some(Objective::CarryAFare));
    }

    /// The Standing line names no work that may have all it needs (or be done, the charter signed):
    /// what each still needs is the board's to say.
    #[test]
    fn the_standing_line_holds_however_far_the_works_have_come() {
        let how = Objective::Standing.how(true);
        assert!(how.contains("while one is short of steel"), "{how}");
        assert!(!how.contains("second foundry"), "{how}");
    }

    /// The how-line from where the pilot is: the way there first, each a sentence, and it ends with
    /// how it's done.
    #[test]
    fn the_how_line_begins_with_the_way_there() {
        for o in Objective::ALL {
            let how = o.how(true);
            for (here, there) in
                [(Here::Space, Realm::Space), (Here::Bay, Realm::Bay), (Here::Town, Realm::Town)]
            {
                let line = o.how_from(true, here);
                assert!(line.ends_with(&how), "{o:?} from {here:?}");
                assert_eq!(line == how, o.realm() == there, "{o:?} from {here:?}: {line}");
            }
        }
        let from = |o: Objective, here| o.how_from(true, here);
        assert!(from(Objective::Mine, Here::Bay).starts_with("Up the stairs: E at the cockpit's hatch"));
        assert!(from(Objective::Arm, Here::Space).starts_with("Home first: dock at the ◆. "));
        assert!(from(Objective::Mine, Here::Town).starts_with("Up to your bay (E at a spoke lift's door"));
    }

    #[test]
    fn drones_downed_add_up_across_sessions() {
        let (mut o, mut done, mut downed) = (Objectives::default(), 0u32, 0u32);
        let i = flying(false);
        assert_eq!(o.step(&mut done, &mut downed, &i), Some(Objective::Bounty));
        assert_eq!(
            o.step(&mut done, &mut downed, &ObjectiveInput { drone_kills: 3, ..i }),
            Some(Objective::Mine)
        );
        assert_eq!(downed, 3);
        assert_eq!(done & Objective::FiveDrones.bit(), 0);
        assert_eq!(Objective::FiveDrones.progress(&i, downed), Some((3, FIVE_DRONES)));
        // A new session's world counts from nothing again.
        o.step(&mut done, &mut downed, &ObjectiveInput { drone_kills: 0, ..i });
        o.step(&mut done, &mut downed, &ObjectiveInput { drone_kills: 2, ..i });
        assert_eq!(downed, 5);
        assert!(done & Objective::FiveDrones.bit() != 0);
        // A kill that lands after the pilot is down (a missile still in flight) counts, once.
        o.step(&mut done, &mut downed, &ObjectiveInput { drone_kills: 3, flying: false, ..i });
        o.step(&mut done, &mut downed, &ObjectiveInput { drone_kills: 3, ..i });
        assert_eq!(downed, 6);
    }

    #[test]
    fn a_sector_without_landmarks_or_rocks_skips_what_needs_them() {
        let i = ObjectiveInput { survival: true, flying: true, ..Default::default() };
        assert_eq!(Objectives::current(bits(&HOUR), &i), Some(Objective::Deliver));
        let all: u32 = Objective::ALL.iter().map(|o| o.bit()).sum();
        assert_eq!(Objectives::current(all, &flying(true)), None);
        assert_eq!(Objectives::current(all, &in_bay(flying(true))), None);
    }

    /// The Almagest's ace is the drone the roster names as one, nearer drones or not; with none out, the
    /// drones'.
    #[test]
    fn the_aces_waypoint_is_the_ace_by_its_name_else_the_drones() {
        use crate::interp::EntityTrack;
        use bc_proto::snapshot::EntityState;
        use bc_proto::{Faction, PilotKind};
        let mut core = crate::ClientCore::new(crate::ClientConfig {
            name: "test".into(),
            pilot: PilotKind::Human,
            frame: FrameId::Argo,
            faction: Faction::Colonies,
        });
        let drone = |slot: u16, pos: Vec3| EntityState {
            slot,
            faction: Faction::Almagest,
            pilot: PilotKind::Drone,
            pos,
            ..EntityState::default()
        };
        let world = &mut core.world;
        world.entities[3] = Some(EntityTrack::new(10, drone(3, Vec3::new(100.0, 0.0, 0.0))));
        world.roster.insert(3, ("Drone 3".into(), PilotKind::Drone));
        let from = Vec3::ZERO;
        let drones = waypoint_at(&core, Waypoint::Drones, from, 10.0);
        assert_eq!(waypoint_at(&core, Waypoint::Ace, from, 10.0), drones, "no ace out: the drones");
        assert_eq!(drones, Some((Vec3::new(100.0, 0.0, 0.0), bc_sim::content::drone_name().to_uppercase())));
        let world = &mut core.world;
        world.entities[5] = Some(EntityTrack::new(10, drone(5, Vec3::new(0.0, 0.0, 900.0))));
        world.roster.insert(5, ("LYRA".into(), PilotKind::Drone));
        assert_eq!(
            waypoint_at(&core, Waypoint::Ace, from, 10.0),
            Some((Vec3::new(0.0, 0.0, 900.0), "LYRA".to_string())),
            "the ace, past a nearer drone"
        );
        // Its wreck is no waypoint.
        let world = &mut core.world;
        let wreck = EntityState {
            flags: bc_proto::snapshot::ent_flags::WRECK,
            ..drone(5, Vec3::new(0.0, 0.0, 900.0))
        };
        world.entities[5] = Some(EntityTrack::new(10, wreck));
        assert_eq!(waypoint_at(&core, Waypoint::Ace, from, 10.0), drones);
    }
}
