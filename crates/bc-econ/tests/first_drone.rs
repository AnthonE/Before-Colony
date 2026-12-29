//! A new pilot's first sortie is one they can win: the suit they arrive with (`Hangar::starter`)
//! against the scout off the dock (`bc_sim::sim::scouts`), over a run of seeds, flown by the
//! kit-aware pilot and by one with a beginner's hands. The patrols are out, as in the game. (Without
//! its beam rifle neither ever downs it, which is why an Arrival is given one.)

use bc_econ::{Hangar, Item};
use bc_proto::buttons::{FLIGHT_ASSIST, GRIP};
use bc_proto::{Faction, FrameId, InputCmd, Part, PilotKind, WeaponKind};
use bc_sim::ai::{self, AiState, DroneProfile, PILOT};
use bc_sim::content::{frame, weapon};
use bc_sim::math::Rng;
use bc_sim::perception::Perception;
use bc_sim::sim::Loadout;
use bc_sim::sim::scouts::post;
use bc_sim::tuning::FlightRules;
use bc_sim::{Sim, SimConfig, aim};
use glam::Vec3;

/// Whose hands are on the stick.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hands {
    /// The kit-aware pilot's: a perfect lead, a thought ten times a second.
    Pilot,
    /// A beginner's: a thought every two thirds of a second, and the crosshair on the drone itself,
    /// never ahead of it, a fifth of a second late and a third of a degree off.
    Beginner,
}

/// How far the beginner fights from, m.
const BEGINNER: DroneProfile = DroneProfile { preferred_range: 800.0, fire_range_frac: 0.3, ..PILOT };
const LATE: usize = 6;
const SHAKE: f32 = 0.006;

#[derive(Clone, Copy, Debug)]
struct Sortie {
    /// Seconds from the launch to the scout down, if it was.
    downed: Option<u32>,
    lost: Option<u32>,
    /// The torso's armour left, of what it launched with.
    torso: f32,
}

/// Launches `suit` from a bay and flies it at the scout for up to `secs`.
fn sortie(seed: u64, suit: &Loadout, hands: Hands, secs: u32) -> Sortie {
    let (profile, think) = if hands == Hands::Pilot { (PILOT, 3) } else { (BEGINNER, 20) };
    let cfg = SimConfig {
        target_drones: 24,
        seed,
        flight: FlightRules::Anime,
        survival: true,
        ..SimConfig::default()
    };
    let mut sim = Sim::new(cfg);
    for _ in 0..(seed as u32 * 37) % 900 {
        sim.step();
    }
    let me = sim
        .launch_from(FrameId::Argo, Faction::Colonies, PilotKind::Human, suit, (seed % 99 + 1) as u8)
        .unwrap();
    let scout = sim.field_scout(me).expect("a scout");
    let i = me.idx();
    let spec = frame(FrameId::Argo);
    let whole = spec.part_hp[Part::Torso as usize] * suit.parts[Part::Torso as usize];
    let mut brain = AiState { rng: seed as u32 * 7 + 1, anchor: post(i), ..AiState::default() };
    let mut p = Perception::default();
    let mut seen = [post(i); LATE];
    let mut shake = Rng::new(seed ^ 0x5eed);
    let mut out = Sortie { downed: None, lost: None, torso: 0.0 };
    for n in 0..secs * 30 {
        let t = sim.next_tick();
        let cmd = if n < 30 {
            // In the cradle, then let go.
            InputCmd { tick: t, buttons: FLIGHT_ASSIST | GRIP, aim: sim.suits.aim[i], ..InputCmd::default() }
        } else {
            sim.perceive_into(i, &mut p);
            if t >= brain.think_at {
                ai::think(&p, &mut brain, t, &profile, weapon(spec.loadout[0].unwrap().weapon).range);
                brain.think_at = t + think;
            }
            let target = p.get(brain.target).copied();
            let mut cmd = ai::drive(&p.me, target.as_ref(), &mut brain, t, &profile, spec);
            if let (Hands::Beginner, Some(foe)) = (hands, target) {
                seen.rotate_left(1);
                seen[LATE - 1] = foe.pos;
                let to = seen[0] - (p.me.pos + p.me.rot * spec.eye());
                let off = Vec3::new(shake.signed(), shake.signed(), shake.signed()) * SHAKE;
                cmd.aim = (to.normalize() + off).normalize();
                cmd.converge = aim::encode(to.length());
            }
            cmd
        };
        sim.set_input(me, cmd);
        sim.step();
        out.torso = sim.suits.part_hp[i][Part::Torso as usize].max(0.0) / whole;
        if !sim.suits.alive.get(i) {
            out.lost = Some(n / 30);
            break;
        }
        if !sim.suits.valid(scout) || !sim.suits.alive.get(scout.idx()) {
            out.downed = Some(n / 30);
            break;
        }
    }
    out
}

/// Flies 32 sorties, one a seed: how many downed the scout, how many lost the suit.
fn sorties(hands: Hands, suit: &Loadout) -> (usize, usize) {
    let runs: Vec<Sortie> = (1..=32).map(|s| sortie(s, suit, hands, 240)).collect();
    let mut won: Vec<u32> = runs.iter().filter_map(|r| r.downed).collect();
    won.sort_unstable();
    let lost = runs.iter().filter(|r| r.lost.is_some()).count();
    let torso = runs.iter().filter(|r| r.downed.is_some()).map(|r| r.torso).fold(1.0, f32::min);
    println!("{hands:?}: {}/32, lost {lost}, s {won:?}, the least torso left {torso:.2}", won.len());
    (won.len(), lost)
}

#[test]
fn a_new_pilot_wins_their_first_fight_with_the_rifle_they_were_given() {
    let mut hangar = Hangar::starter();
    hangar.fit(Item::Weapon(WeaponKind::BeamRifle)).expect("the rifle in their stores goes on");
    let suit = hangar.suit().expect("a suit").loadout();
    let (won, lost) = sorties(Hands::Pilot, &suit);
    assert!(won >= 31 && lost == 0, "the pilot: {won} won, {lost} lost");
    let (won, lost) = sorties(Hands::Beginner, &suit);
    assert!(won >= 28 && lost <= 1, "a beginner: {won} won, {lost} lost");
}
