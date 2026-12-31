//! First-flight hints: one short line at a time, each gone once the pilot does what it says (or
//! after a while), and never shown again once seen (the seen set is kept with the settings).
//! Flying hints come while flying, the hangar bay's (survival rules) while on foot in it, and the
//! town's while down there. The surface's come when they mean something: arming the grip near a
//! body, walking once on one, hiding once in a hide spot; and the way home when it's near (the
//! docking hub's face to land on); and on foot, hungry, where meals are served.

/// A hint. Each one's bit in the seen set is its discriminant, kept in players' browsers: a number
/// never moves, and a retired one's (18, 19, 21, 22) is never used again. New ones go at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Hint {
    Thrust = 0,
    Boost = 1,
    Fire = 2,
    FlightAssist = 3,
    Salvage = 4,
    Menu = 5,
    /// On foot: walking and looking; using what's in view; boarding at the hatch.
    Walk = 6,
    Use = 7,
    Launch = 8,
    /// Survival rules, flying: docking to go home.
    Dock = 9,
    /// Flying: the cockpit view (players from other games press V, which is flight assist here).
    Camera = 10,
    /// Flying near something to land on: arming the grip.
    Grip = 11,
    /// On a body: walking, hopping, crouching, letting go.
    Surface = 12,
    /// In a hide spot: hiding.
    Hide = 13,
    /// Flying: the map, and the objective's waypoint.
    Map = 14,
    /// Flying with a hostile near: locking on.
    Lock = 15,
    /// Locked on: the burst step.
    Step = 16,
    /// On foot in the bay (survival): the airlock, onto Bay Row.
    Airlock = 17,
    /// Flying near the docking hub (survival): home by its dock, or landing on its face and
    /// walking in at the deck hatch.
    HubLanding = 20,
    /// On foot, hungry or starving (`docs/LIFE.md`): where meals are served.
    Hungry = 23,
    /// On foot in the ring's town (`docs/FREE_ROAM.md`): the cars at its kerbs, the Watch, and the
    /// lift up to the bay.
    Town = 24,
}

impl Hint {
    /// In the order they're shown.
    pub const ALL: [Hint; 21] = [
        Hint::Walk,
        // Woken in the town: what's there, and the way up to the bay.
        Hint::Town,
        Hint::Use,
        Hint::Airlock,
        Hint::Launch,
        Hint::Hungry,
        Hint::Thrust,
        Hint::Map,
        Hint::Boost,
        Hint::Fire,
        Hint::Lock,
        Hint::Step,
        Hint::Camera,
        Hint::FlightAssist,
        Hint::Salvage,
        Hint::Dock,
        Hint::Grip,
        Hint::HubLanding,
        Hint::Surface,
        Hint::Hide,
        Hint::Menu,
    ];

    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    /// Shown on foot, in the hangar bay or the town (else while flying).
    fn on_foot(self) -> bool {
        matches!(self, Hint::Walk | Hint::Use | Hint::Launch | Hint::Airlock | Hint::Hungry | Hint::Town)
    }

    /// Whether it's where it belongs: the bay's in the bay, the town's in the town.
    fn in_place(self, i: &HintInput) -> bool {
        match self {
            Hint::Use | Hint::Launch | Hint::Airlock => !i.on_deck && !i.in_town,
            Hint::Town => i.in_town,
            _ => true,
        }
    }

    /// Whether it means something now: the surface's hints wait for their moment, the bay's for
    /// the bay and the town's for the town.
    fn due(self, i: &HintInput) -> bool {
        match self {
            Hint::Use | Hint::Launch => !i.on_deck && !i.in_town,
            Hint::Airlock => !i.on_deck && !i.in_town && i.survival,
            Hint::Town => i.in_town,
            Hint::Dock => i.survival,
            Hint::HubLanding => i.survival && i.near_hub,
            Hint::Grip => i.near_surface && !i.gripping,
            Hint::Surface => i.grounded,
            Hint::Hide => i.grounded && i.in_hide_spot,
            Hint::Lock => i.hostile_near && !i.locked,
            Hint::Step => i.locked,
            Hint::Hungry => i.hungry,
            _ => true,
        }
    }

    /// What it says; `shooter`: the pilot flies with shooter controls (`crate::upright`), not the
    /// simulator's.
    pub fn text(self, shooter: bool) -> &'static str {
        match self {
            Hint::Thrust if shooter => {
                "W A S D fly where you look, Space / C (or Ctrl) rise and sink. The mouse aims; the view stays upright."
            }
            Hint::Thrust => "W A S D and Space / C thrust. The mouse aims; Q / E roll.",
            Hint::Boost if shooter => {
                "Shift boosts whichever way you go (it spends propellant: watch the gauge), X brakes hard."
            }
            Hint::Boost => "Shift boosts (it spends propellant: watch the gauge), X brakes, R turns fast.",
            Hint::Fire => {
                "Left and right mouse fire (hold a beam rifle's to charge it), F strikes in melee, H is the suit's special."
            }
            Hint::FlightAssist if shooter => {
                "Hold V to turn flight assist off: then nothing slows you down, like a real spacecraft."
            }
            Hint::FlightAssist => {
                "V turns flight assist off: then nothing slows you down, like a real spacecraft."
            }
            Hint::Salvage => "G grabs wreckage and ore, B stows it. Bring it to the colony's dock.",
            Hint::Menu => "Esc opens the menu. F1 (or ?) lists every control.",
            Hint::Walk => "W A S D walk, Shift runs, Space jumps. The mouse looks.",
            Hint::Use => {
                "Look at a terminal and press E: the fabricator and the stores on the right, the \
                 exchange by the doors, the suit's console at its feet."
            }
            Hint::Launch => {
                "Up the stairs to the catwalk: at the cockpit hatch E launches the suit out of your bay's door into space."
            }
            Hint::Airlock => {
                "The airlock you came in by: E steps out onto Bay Row, the base's deck, where the other pilots' bays open too. E at your own door brings you back in."
            }
            Hint::Town => {
                "E takes a cab from the rank by a lift, or any car (the Watch minds that). E at a spoke lift's door (Hub Gate's stands over the boulevard) rides up to your bay, where your suit is; Q there rides across the hub to another lift's square. It minds knocks too, and driving where people walk."
            }
            Hint::HubLanding => {
                "Home is the docking hub: rest in its dock's ring of lights and press Enter, or arm the grip (L), land on its face near the middle and walk onto the deck hatch."
            }
            Hint::Dock => "To go home, come to rest inside the dock's ring of lights and press Enter.",
            Hint::Camera => "Tab (or the mouse wheel) switches between the cockpit and the chase camera.",
            Hint::Grip => "L arms your grip: come in slow and close, and it lands you",
            Hint::Surface => {
                "W A S D walk - Shift runs - Space hops, hold it to lift off - C crouches - L lets go"
            }
            Hint::Hide => {
                "Crouch still in a hide spot and sensors lose you. Log off here and your suit stays hidden"
            }
            Hint::Map => "M opens the chart. Pick where to go, then N: the auto-nav flies you there.",
            Hint::Lock => {
                "Y (or the middle button) locks on: W closes in, A / D circle it, ◆ shows where to lead. Hold Y to let go."
            }
            Hint::Step => "Double-tap a direction (W A S D, Space, C) to burst-step that way: a quick dodge.",
            Hint::Hungry => {
                "Hungry, you bear less G in flight. Your bay's terminals serve meals: their KITCHEN tab."
            }
        }
    }

    /// Longest it stays up if the pilot doesn't do it, s.
    fn max_secs(self) -> f64 {
        match self {
            Hint::Thrust | Hint::Fire | Hint::Walk => 20.0,
            Hint::Use | Hint::Launch | Hint::Airlock | Hint::HubLanding | Hint::Hungry | Hint::Town => 30.0,
            Hint::Dock | Hint::Camera | Hint::Grip | Hint::Hide | Hint::Map | Hint::Lock | Hint::Step => 15.0,
            Hint::Surface => 20.0,
            _ => 9.0,
        }
    }
}

/// What the pilot is doing this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct HintInput {
    /// Flying (alive, in the world, controls live).
    pub flying: bool,
    pub thrusting: bool,
    pub boosting: bool,
    pub firing: bool,
    pub toggled_assist: bool,
    /// Switched between the chase camera and the cockpit.
    pub switched_camera: bool,
    pub grabbing: bool,
    /// Survival rules (the hangar's hints, and docking's).
    pub survival: bool,
    /// On foot in the hangar bay (controls live), walking about, using something, boarding.
    pub walking: bool,
    pub strolling: bool,
    pub using: bool,
    pub boarding: bool,
    /// Asked to dock.
    pub docking: bool,
    /// Flying within a kilometre of something it could land on.
    pub near_surface: bool,
    /// On a body, in its grip (caught, standing, or aloft).
    pub gripping: bool,
    /// Standing on a body.
    pub grounded: bool,
    /// Walking on it (the stick held), and hopping this frame.
    pub walked: bool,
    pub hopped: bool,
    /// In one of a landmark's hide spots, and hidden (sensors have lost it).
    pub in_hide_spot: bool,
    pub hidden: bool,
    /// Opened the map.
    pub opened_map: bool,
    /// A hostile within a couple of kilometres, and the pilot locked on to one.
    pub hostile_near: bool,
    pub locked: bool,
    /// Asked for a burst step.
    pub stepped: bool,
    /// On foot out on Bay Row, the base's deck.
    pub on_deck: bool,
    /// On foot (or at the wheel) down in the ring's town.
    pub in_town: bool,
    /// Used the airlock.
    pub went_down: bool,
    /// Flying within a couple of kilometres of the docking hub's mouth.
    pub near_hub: bool,
    /// The pilot's body is hungry or starving (survival: the server's word).
    pub hungry: bool,
}

/// Not a hint: the seen set's top bit, set once the pilot has boarded at the hatch (their first
/// launch), which a hint seen out of patience doesn't stand for.
pub const LAUNCHED: u32 = 1 << 31;
const _: () = assert!(Hint::ALL.len() < 31, "the hints' bits stay clear of LAUNCHED");

/// Seconds between one hint and the next.
const GAP: f64 = 2.0;
/// How long an action must go on to count (a tap on W isn't having learnt to fly).
const DOING: f64 = 1.0;

/// The hint on screen, and when the next may come.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hints {
    current: Option<(Hint, f64)>,
    /// How long the current hint's action has gone on.
    doing: f64,
    /// The pilot hopped while the surface's hint was up.
    hopped: bool,
    next_at: f64,
}

impl Hints {
    /// Steps once a frame; `seen` is the settings' seen set, and is updated. Returns the hint to
    /// show.
    pub fn step(&mut self, seen: &mut u32, now: f64, dt: f64, i: &HintInput) -> Option<Hint> {
        // Done, whether or not its hint was up: the cockpit boarded, the airlock used.
        if i.boarding {
            *seen |= Hint::Launch.bit() | LAUNCHED;
        }
        if i.went_down {
            *seen |= Hint::Airlock.bit();
        }
        if !i.flying && !i.walking {
            // Nothing new while dead or in a menu; the one up stays for later.
            return None;
        }
        if let Some((h, _)) = self.current
            && (h.on_foot() != i.walking || !h.in_place(i))
        {
            // Its place is elsewhere (flying, or on foot; the bay, the town):
            // it steps aside, unseen, to come again there, and one due here may come meanwhile
            // (kept up, it held off every flying hint through a sortie launched under it).
            self.current = None;
        }
        if let Some((h, since)) = self.current {
            let acting = match h {
                Hint::Thrust => i.thrusting,
                Hint::Boost => i.boosting,
                Hint::Fire => i.firing,
                Hint::FlightAssist => i.toggled_assist,
                Hint::Salvage => i.grabbing,
                Hint::Menu => false,
                Hint::Walk => i.strolling,
                Hint::Use => i.using,
                Hint::Launch => i.boarding,
                Hint::Dock => i.docking,
                Hint::Camera => i.switched_camera,
                Hint::Grip => i.gripping,
                Hint::Surface => i.walked,
                Hint::Hide => i.hidden,
                Hint::Map => i.opened_map,
                Hint::Lock => i.locked,
                Hint::Step => i.stepped,
                Hint::Airlock => i.went_down,
                Hint::Town => i.using,
                Hint::HubLanding => i.docking || i.gripping,
                // Fed again.
                Hint::Hungry => !i.hungry,
            };
            self.doing = if acting { self.doing + dt } else { self.doing };
            self.hopped |= i.hopped;
            let at_once = matches!(
                h,
                Hint::FlightAssist
                    | Hint::Camera
                    | Hint::Salvage
                    | Hint::Use
                    | Hint::Launch
                    | Hint::Dock
                    | Hint::Grip
                    | Hint::Hide
                    | Hint::Map
                    | Hint::Lock
                    | Hint::Step
                    | Hint::Airlock
                    | Hint::HubLanding
                    | Hint::Hungry
            );
            // The surface's: a second of walking, and a hop.
            let done = if h == Hint::Surface {
                self.doing >= DOING && self.hopped
            } else {
                self.doing >= DOING || (acting && at_once)
            };
            if done || now - since > h.max_secs() {
                *seen |= h.bit();
                self.current = None;
                self.next_at = now + GAP;
            } else {
                return Some(h);
            }
        }
        if now < self.next_at {
            return None;
        }
        // Bay Row has nothing yet to keep a new pilot from their first
        // sortie: its airlock's hint waits until they've launched once (not merely seen the
        // launch's hint: that one goes by itself after a while).
        let waits = |h: Hint| h == Hint::Airlock && *seen & LAUNCHED == 0;
        let h = Hint::ALL
            .into_iter()
            .find(|&h| *seen & h.bit() == 0 && h.on_foot() == i.walking && h.due(i) && !waits(h))?;
        self.current = Some((h, now));
        self.doing = 0.0;
        self.hopped = false;
        Some(h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(h: &mut Hints, seen: &mut u32, t: &mut f64, secs: f64, i: HintInput) -> Option<Hint> {
        let mut last = None;
        let end = *t + secs;
        while *t < end {
            *t += 0.05;
            last = h.step(seen, *t, 0.05, &i);
        }
        last
    }

    #[test]
    fn hints_come_in_order_and_go_when_done() {
        let (mut h, mut seen, mut t) = (Hints::default(), 0u32, 0.0);
        let flying = HintInput { flying: true, ..Default::default() };
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, flying), Some(Hint::Thrust));
        // Thrusting for a second clears it.
        run(&mut h, &mut seen, &mut t, 1.2, HintInput { thrusting: true, ..flying });
        assert!(seen & Hint::Thrust.bit() != 0);
        // Then the map: opening it clears it at once.
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, flying), Some(Hint::Map));
        run(&mut h, &mut seen, &mut t, 0.05, HintInput { opened_map: true, ..flying });
        assert!(seen & Hint::Map.bit() != 0);
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, flying), Some(Hint::Boost));
    }

    #[test]
    fn switching_the_camera_clears_its_hint() {
        let (mut h, mut seen, mut t) = (Hints::default(), 0u32, 0.0);
        let flying = HintInput { flying: true, ..Default::default() };
        // Everything before it already seen.
        for x in [Hint::Thrust, Hint::Map, Hint::Boost, Hint::Fire] {
            seen |= x.bit();
        }
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, flying), Some(Hint::Camera));
        run(&mut h, &mut seen, &mut t, 0.05, HintInput { switched_camera: true, ..flying });
        assert!(seen & Hint::Camera.bit() != 0);
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, flying), Some(Hint::FlightAssist));
    }

    #[test]
    fn a_hint_ignored_goes_away_and_is_not_repeated() {
        let (mut h, mut seen, mut t) = (Hints::default(), 0u32, 0.0);
        let flying = HintInput { flying: true, ..Default::default() };
        run(&mut h, &mut seen, &mut t, 25.0, flying);
        assert!(seen & Hint::Thrust.bit() != 0);
        // A new session with the same seen set starts further on.
        let mut h2 = Hints::default();
        let mut t2 = 0.0;
        let first = run(&mut h2, &mut seen, &mut t2, 0.1, flying);
        assert_ne!(first, Some(Hint::Thrust));
    }

    #[test]
    fn the_way_out_and_home_is_hinted_where_it_means_something() {
        let bay = HintInput { walking: true, survival: true, ..Default::default() };
        let walked = Hint::Walk.bit() | Hint::Use.bit();
        // Launched once: the airlock onto Bay Row, gone once it's used; out there, none of the bay's.
        let (mut h, mut seen, mut t) = (Hints::default(), walked | Hint::Launch.bit() | LAUNCHED, 0.0);
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, bay), Some(Hint::Airlock));
        assert!(Hint::Airlock.text(false).contains("Bay Row"));
        run(&mut h, &mut seen, &mut t, 0.05, HintInput { went_down: true, ..bay });
        assert!(seen & Hint::Airlock.bit() != 0);
        let (mut h, mut seen, mut t) = (Hints::default(), Hint::Walk.bit(), 0.0);
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, HintInput { on_deck: true, ..bay }), None);
        // Down in the town, its own.
        let town = HintInput { in_town: true, ..bay };
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, town), Some(Hint::Town));
        // Arcade has no bay to step out of.
        let (mut h, mut seen, mut t) = (Hints::default(), walked, 0.0);
        let arcade = HintInput { survival: false, ..bay };
        assert_ne!(run(&mut h, &mut seen, &mut t, 0.1, arcade), Some(Hint::Airlock));
        // Before the first launch, the launch's hint comes first; Bay Row's after it, and not
        // before a launch however long the launch's hint stays up unheeded.
        let (mut h, mut seen, mut t) = (Hints::default(), walked, 0.0);
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, bay), Some(Hint::Launch));
        run(&mut h, &mut seen, &mut t, 31.0, bay);
        assert!(seen & Hint::Launch.bit() != 0);
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, bay), None);
        let (mut h, mut seen, mut t) = (Hints::default(), walked, 0.0);
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, bay), Some(Hint::Launch));
        run(&mut h, &mut seen, &mut t, 0.1, HintInput { boarding: true, ..bay });
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, bay), Some(Hint::Airlock));
        // Flying near the hub, the way home by landing.
        let mut seen = Hint::ALL.iter().fold(0, |a, h| a | h.bit()) & !Hint::HubLanding.bit();
        let (mut h, mut t) = (Hints::default(), 0.0);
        let near = HintInput { flying: true, survival: true, near_hub: true, ..Default::default() };
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, near), Some(Hint::HubLanding));
        run(&mut h, &mut seen, &mut t, 0.05, HintInput { gripping: true, ..near });
        assert!(seen & Hint::HubLanding.bit() != 0);
    }

    #[test]
    fn the_bays_hints_come_on_foot_and_the_flying_ones_wait() {
        let (mut h, mut seen, mut t) = (Hints::default(), 0u32, 0.0);
        let walking = HintInput { walking: true, survival: true, ..Default::default() };
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, walking), Some(Hint::Walk));
        run(&mut h, &mut seen, &mut t, 1.2, HintInput { strolling: true, ..walking });
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, walking), Some(Hint::Use));
        // Out flying, the bay's hint isn't shown (a flying one may be); back on foot, it's back.
        let flying = HintInput { flying: true, survival: true, ..Default::default() };
        assert_ne!(run(&mut h, &mut seen, &mut t, 0.5, flying), Some(Hint::Use));
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, walking), Some(Hint::Use));
        run(&mut h, &mut seen, &mut t, 0.2, HintInput { using: true, ..walking });
        assert!(seen & Hint::Use.bit() != 0);
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, walking), Some(Hint::Launch));
        run(&mut h, &mut seen, &mut t, 0.2, HintInput { boarding: true, ..walking });
        // Flying: the flight hints, and (survival) docking before the menu.
        let mut order = Vec::new();
        for _ in 0..4_000 {
            if let Some(x) = run(&mut h, &mut seen, &mut t, 0.05, flying)
                && order.last() != Some(&x)
            {
                order.push(x);
            }
        }
        let dock = order.iter().position(|x| *x == Hint::Dock).expect("docking's hint");
        let menu = order.iter().position(|x| *x == Hint::Menu).expect("the menu's hint");
        assert!(dock < menu, "{order:?}");
        // Under arcade rules there's no docking hint.
        let (mut h, mut seen, mut t) = (Hints::default(), 0u32, 0.0);
        let arcade = HintInput { flying: true, ..Default::default() };
        for _ in 0..4_000 {
            assert_ne!(run(&mut h, &mut seen, &mut t, 0.05, arcade), Some(Hint::Dock));
        }
    }

    #[test]
    fn a_sortie_launched_under_a_bay_hint_still_gets_the_flying_ones() {
        // The launch's own hint is up when the pilot boards at the hatch.
        let (mut h, mut seen, mut t) = (Hints::default(), 0u32, 0.0);
        let walking = HintInput { walking: true, survival: true, ..Default::default() };
        run(&mut h, &mut seen, &mut t, 1.2, HintInput { strolling: true, ..walking });
        run(&mut h, &mut seen, &mut t, GAP + 0.2, walking);
        run(&mut h, &mut seen, &mut t, 0.2, HintInput { using: true, ..walking });
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, walking), Some(Hint::Launch));
        run(&mut h, &mut seen, &mut t, 0.1, HintInput { boarding: true, ..walking });
        // Flying, the first flight's hints come.
        let flying = HintInput { flying: true, survival: true, ..Default::default() };
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, flying), Some(Hint::Thrust));
        // Home again: the airlock's hint, not the launch's (that's done).
        assert!(seen & Hint::Launch.bit() != 0);
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, walking), Some(Hint::Airlock));
    }

    #[test]
    fn the_flight_hints_teach_the_controls_flown() {
        assert!(Hint::Thrust.text(true).contains("where you look"));
        assert!(Hint::Thrust.text(false).contains("Q / E roll"));
        // The shooter's RCS turns by itself, and its V is held.
        assert!(!Hint::Boost.text(true).contains('R'));
        assert!(Hint::Boost.text(false).contains("R turns fast"));
        assert!(Hint::FlightAssist.text(true).starts_with("Hold V"));
        for h in Hint::ALL {
            assert!(!h.text(true).is_empty() && !h.text(false).is_empty());
        }
    }

    #[test]
    fn nothing_while_not_flying_and_nothing_when_all_seen() {
        let (mut h, mut seen, mut t) = (Hints::default(), 0u32, 0.0);
        assert_eq!(run(&mut h, &mut seen, &mut t, 5.0, HintInput::default()), None);
        let mut all = Hint::ALL.iter().fold(0, |a, h| a | h.bit());
        let flying = HintInput { flying: true, ..Default::default() };
        assert_eq!(run(&mut h, &mut all, &mut t, 5.0, flying), None);
    }

    #[test]
    fn the_seen_bits_never_move() {
        // Old settings keep their meanings (the retired city's are left empty).
        assert_eq!((Hint::Grip.bit(), Hint::Surface.bit(), Hint::Hide.bit()), (1 << 11, 1 << 12, 1 << 13));
        assert_eq!((Hint::Airlock.bit(), Hint::HubLanding.bit()), (1 << 17, 1 << 20));
        assert_eq!((Hint::Hungry.bit(), Hint::Town.bit()), (1 << 23, 1 << 24));
        let mut bits: Vec<u32> = Hint::ALL.iter().map(|h| h.bit()).collect();
        bits.sort_unstable();
        bits.dedup();
        assert_eq!(bits.len(), Hint::ALL.len(), "every hint listed once");
    }

    #[test]
    fn a_hungry_pilot_on_foot_is_sent_to_the_menu() {
        let (mut h, mut t) = (Hints::default(), 0.0);
        let mut seen = Hint::ALL.iter().filter(|h| **h != Hint::Hungry).fold(0, |a, h| a | h.bit());
        let bay = HintInput { walking: true, survival: true, ..Default::default() };
        assert_eq!(run(&mut h, &mut seen, &mut t, 5.0, bay), None, "fed: nothing");
        // Hungry, flying: it waits for their feet.
        let flying = HintInput { flying: true, survival: true, hungry: true, ..Default::default() };
        assert_eq!(run(&mut h, &mut seen, &mut t, 5.0, flying), None);
        let hungry = HintInput { hungry: true, ..bay };
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, hungry), Some(Hint::Hungry));
        // Gone once they've eaten.
        run(&mut h, &mut seen, &mut t, 0.05, bay);
        assert!(seen & Hint::Hungry.bit() != 0);
        assert!(Hint::Hungry.text(true).contains("bay's terminal"));
    }

    #[test]
    fn the_surfaces_hints_come_when_they_mean_something() {
        let (mut h, mut t) = (Hints::default(), 0.0);
        // Everything else seen.
        let mut seen = Hint::ALL
            .iter()
            .filter(|h| !matches!(h, Hint::Grip | Hint::Surface | Hint::Hide))
            .fold(0, |a, h| a | h.bit());
        let flying = HintInput { flying: true, ..Default::default() };
        assert_eq!(run(&mut h, &mut seen, &mut t, 5.0, flying), None, "nothing to land on");
        // Near a body: arm the grip; caught, it's done.
        let near = HintInput { near_surface: true, ..flying };
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, near), Some(Hint::Grip));
        run(&mut h, &mut seen, &mut t, 0.1, HintInput { gripping: true, ..near });
        assert!(seen & Hint::Grip.bit() != 0);
        // Standing on it: walking alone doesn't clear the surface's hint; a hop as well does.
        let grounded = HintInput { gripping: true, grounded: true, ..flying };
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, grounded), Some(Hint::Surface));
        assert_eq!(
            run(&mut h, &mut seen, &mut t, 2.0, HintInput { walked: true, ..grounded }),
            Some(Hint::Surface)
        );
        run(&mut h, &mut seen, &mut t, 0.05, HintInput { hopped: true, ..grounded });
        assert!(seen & Hint::Surface.bit() != 0);
        // Not in a hide spot: nothing; in one, hiding is explained until the suit is hidden.
        assert_eq!(run(&mut h, &mut seen, &mut t, GAP + 0.2, grounded), None);
        let spot = HintInput { in_hide_spot: true, ..grounded };
        assert_eq!(run(&mut h, &mut seen, &mut t, 0.1, spot), Some(Hint::Hide));
        run(&mut h, &mut seen, &mut t, 0.05, HintInput { hidden: true, ..spot });
        assert!(seen & Hint::Hide.bit() != 0);
    }
}
