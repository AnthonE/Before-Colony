//! Weapons, hit detection, part damage and sabers.
#![allow(clippy::disallowed_types, clippy::disallowed_methods, clippy::disallowed_macros)]

use bc_proto::buttons::{FIRE_PRIMARY, FIRE_SECONDARY, MELEE};
use bc_proto::events::Event;
use bc_proto::{Faction, FrameId, InputCmd, Part, PilotKind, WeaponKind};
use bc_sim::collide::sweep_capsules;
use bc_sim::content::{Capsule, frame};
use bc_sim::math::{Rng, look_rotation};
use bc_sim::world::{COLONY_CENTER, COLONY_RADIUS, inside_colony};
use bc_sim::{DT, Sim, SimConfig, SuitId};
use glam::{Quat, Vec3};

fn empty() -> Sim {
    Sim::new(SimConfig { target_drones: 0, field_rocks: 0, ..SimConfig::default() })
}

fn human(sim: &mut Sim, frame: FrameId, faction: Faction, pos: Vec3, facing: Vec3) -> SuitId {
    sim.spawn_at(frame, faction, PilotKind::Human, pos, look_rotation(facing, Vec3::Y)).unwrap()
}

fn events_since(sim: &Sim, from: u32) -> Vec<Event> {
    (from..sim.events.next_seq()).filter_map(|s| sim.events.get(s).copied()).collect()
}

fn hold(sim: &mut Sim, id: SuitId, buttons: u16, aim: Vec3) {
    let t = sim.next_tick();
    sim.set_input(id, InputCmd { tick: t, view_tick_q4: t << 4, aim, buttons, ..InputCmd::default() });
}

#[test]
fn fast_shots_never_tunnel() {
    // 10 000 random 3 km/s shots (100 m per tick) at a 1 m-radius capsule, stepped tick by tick.
    let caps = [Capsule { a: Vec3::new(0.0, -2.0, 0.0), b: Vec3::new(0.0, 2.0, 0.0), r: 1.0 }];
    let mut rng = Rng::new(3);
    for n in 0..10_000 {
        let d = Vec3::new(rng.signed(), rng.signed(), rng.signed()).normalize_or(Vec3::X);
        // Aim at a random point inside the capsule.
        let axis_p = Vec3::new(0.0, rng.signed() * 2.0, 0.0);
        let off = Vec3::new(rng.signed(), 0.0, rng.signed()).normalize_or(Vec3::X) * rng.next_f32() * 0.9;
        let q = axis_p + off;
        let mut p = q - d * (50.0 + rng.next_f32() * 3_000.0);
        let step = d * 3_000.0 * DT;
        let mut hit = false;
        for _ in 0..40 {
            if sweep_capsules(p, p + step, 0.1, &caps, Vec3::ZERO, Quat::IDENTITY, 0).is_some() {
                hit = true;
                break;
            }
            p += step;
        }
        assert!(hit, "shot {n} tunneled");
    }
}

/// Tap fires, hold charges: a press fires the rifle as ever; held past its tap it charges (and
/// says so), and let go on a full charge the charged shot leaves; let go sooner, only the tap's
/// shot went.
#[test]
fn a_tap_fires_and_a_held_trigger_charges_a_sniper_shot() {
    let mut sim = empty();
    let argo = human(&mut sim, FrameId::Argo, Faction::Colonies, Vec3::new(0.0, 1_000.0, 0.0), Vec3::Z);
    let from = sim.events.next_seq();
    let fly = |sim: &mut Sim, ticks: u32, buttons: u16| {
        for _ in 0..ticks {
            hold(sim, argo, buttons, Vec3::Z);
            sim.step();
        }
    };
    // A tap.
    fly(&mut sim, 1, FIRE_PRIMARY);
    fly(&mut sim, 30, 0);
    // Held for a full charge, then let go.
    fly(&mut sim, 40, FIRE_PRIMARY);
    assert!(sim.own_state(argo.idx()).charge > 0.99, "{}", sim.own_state(argo.idx()).charge);
    fly(&mut sim, 1, 0);
    fly(&mut sim, 40, 0);
    // Held, but not for long enough.
    fly(&mut sim, 20, FIRE_PRIMARY);
    fly(&mut sim, 40, 0);
    let spawned = |kind: WeaponKind| {
        events_since(&sim, from)
            .iter()
            .filter(|e| matches!(e, Event::BeamSpawn { weapon, .. } if *weapon == kind))
            .count()
    };
    assert_eq!(spawned(WeaponKind::BeamRifle), 3, "a shot on each pull");
    assert_eq!(spawned(WeaponKind::BeamRifleCharged), 1, "one charged shot, on the long hold's release");
}

#[test]
fn beam_rifle_hits_and_breaks_parts() {
    let mut sim = empty();
    let argo = human(&mut sim, FrameId::Argo, Faction::Colonies, Vec3::new(0.0, 1_000.0, 0.0), Vec3::Z);
    let target =
        human(&mut sim, FrameId::Corvus, Faction::Almagest, Vec3::new(0.0, 1_002.0, 800.0), -Vec3::Z);
    let from = sim.events.next_seq();
    for _ in 0..90 {
        let muzzle = sim.suits.flight[argo.idx()].pos
            + sim.suits.flight[argo.idx()].rot * bc_sim::content::ArmSlot::Right.muzzle();
        let aim = (sim.suits.flight[target.idx()].pos + Vec3::new(0.0, 2.5, 0.0) - muzzle).normalize();
        // Tap fires: a pull each time it's ready (held, it would charge).
        let pull = if sim.would_fire(argo.idx(), 0) { FIRE_PRIMARY } else { 0 };
        hold(&mut sim, argo, pull, aim);
        sim.step();
    }
    let ev = events_since(&sim, from);
    let spawns = ev.iter().filter(|e| matches!(e, Event::BeamSpawn { .. })).count();
    let hits = ev
        .iter()
        .filter(|e| matches!(e, Event::Hit { target: t, .. } if *t as usize == target.idx()))
        .count();
    assert!(spawns >= 3, "beam spawns: {spawns}");
    assert!(hits >= 3, "hits: {hits}");
    assert!(sim.suits.part_hp[target.idx()][Part::Torso as usize] < 170.0);
}

#[test]
fn losing_an_arm_loses_its_weapon() {
    let mut sim = empty();
    let argo = human(&mut sim, FrameId::Argo, Faction::Colonies, Vec3::new(0.0, 1_000.0, 0.0), Vec3::Z);
    sim.suits.part_hp[argo.idx()][Part::ArmR as usize] = 0.0; // rifle arm gone
    let from = sim.events.next_seq();
    for _ in 0..60 {
        hold(&mut sim, argo, FIRE_PRIMARY | FIRE_SECONDARY, Vec3::Z);
        sim.step();
    }
    let beams = events_since(&sim, from).iter().filter(|e| matches!(e, Event::BeamSpawn { .. })).count();
    assert_eq!(beams, 0, "beam rifle fired without its arm");
    assert!(sim.stats(argo.idx()).shots > 10, "the machine cannon (left arm) should still fire");
}

#[test]
fn heavy_beam_rifle_charges_then_one_shots_a_argo() {
    let mut sim = empty();
    let altair = human(&mut sim, FrameId::Altair, Faction::Colonies, Vec3::new(0.0, 1_000.0, 0.0), Vec3::Z);
    let argo = human(&mut sim, FrameId::Argo, Faction::Almagest, Vec3::new(-3.4, 1_000.6, 1_500.0), -Vec3::Z);
    let from = sim.events.next_seq();
    let mut fired_at = None;
    for k in 0..60 {
        hold(&mut sim, altair, FIRE_PRIMARY, Vec3::Z);
        sim.step();
        if fired_at.is_none() && events_since(&sim, from).iter().any(|e| matches!(e, Event::BeamSpawn { .. }))
        {
            fired_at = Some(k);
        }
    }
    assert!(fired_at.unwrap() >= 17, "fired before charging: tick {fired_at:?}");
    // A pilot's Argo: breached outright, so doomed (`sim::doom`).
    assert!(
        events_since(&sim, from)
            .iter()
            .any(|e| matches!(e, Event::Doomed { suit, .. } if *suit as usize == argo.idx())),
        "the Heavy Beam Rifle should breach an Argo outright"
    );
}

#[test]
fn saber_cuts_and_clashes() {
    let mut sim = empty();
    let a = human(&mut sim, FrameId::Argo, Faction::Colonies, Vec3::new(0.0, 1_000.0, 0.0), Vec3::Z);
    let b = human(&mut sim, FrameId::Argo, Faction::Almagest, Vec3::new(-2.0, 1_000.0, 9.0), -Vec3::Z);
    let from = sim.events.next_seq();
    hold(&mut sim, a, MELEE, Vec3::Z);
    for _ in 0..20 {
        sim.step();
        hold(&mut sim, a, 0, Vec3::Z);
        let tb = sim.next_tick();
        sim.set_input(b, InputCmd { tick: tb, view_tick_q4: tb << 4, aim: -Vec3::Z, ..InputCmd::default() });
    }
    let hits = events_since(&sim, from)
        .iter()
        .filter(|e| matches!(e, Event::Hit { weapon: bc_proto::WeaponKind::BeamSaber, .. }))
        .count();
    assert!(hits >= 1, "saber should connect at 9 m");

    // Both swing at once, face to face: parried.
    let mut sim = empty();
    let a = human(&mut sim, FrameId::Argo, Faction::Colonies, Vec3::new(0.0, 1_000.0, 0.0), Vec3::Z);
    let b = human(&mut sim, FrameId::Argo, Faction::Almagest, Vec3::new(0.0, 1_000.0, 10.0), -Vec3::Z);
    let from = sim.events.next_seq();
    hold(&mut sim, a, MELEE, Vec3::Z);
    hold(&mut sim, b, MELEE, -Vec3::Z);
    for _ in 0..20 {
        sim.step();
        hold(&mut sim, a, 0, Vec3::Z);
        hold(&mut sim, b, 0, -Vec3::Z);
    }
    assert!(events_since(&sim, from).iter().any(|e| matches!(e, Event::Clash { .. })), "expected a clash");
}

#[test]
fn a_suit_skimming_the_colony_is_hit_by_a_shot_aimed_at_it() {
    // A shot whose tick ends inside the colony meets whatever is first along that path: a suit
    // skimming the hull is hit before the hull behind it stops the shot.
    let mut sim = empty();
    let top = COLONY_CENTER + Vec3::Y * (COLONY_RADIUS + 12.5);
    let target = human(&mut sim, FrameId::Corvus, Faction::Almagest, top, Vec3::Z);
    let above = top + Vec3::new(0.0, 700.0, -250.0);
    let argo = human(&mut sim, FrameId::Argo, Faction::Colonies, above, top - above);
    let from = sim.events.next_seq();
    let (mut last, mut fired) = (None, false);
    for _ in 0..30 {
        let f = &sim.suits.flight[argo.idx()];
        let muzzle = f.pos + f.rot * bc_sim::content::ArmSlot::Right.muzzle();
        let aim = (sim.suits.flight[target.idx()].pos - muzzle).normalize();
        hold(&mut sim, argo, if fired { 0 } else { FIRE_PRIMARY }, aim);
        sim.step();
        let shot = sim.projectiles.alive.iter().find(|&k| sim.projectiles.owner[k] as usize == argo.idx());
        fired |= shot.is_some();
        match shot {
            Some(k) => {
                last = Some((sim.projectiles.pos[k], sim.projectiles.vel[k], sim.projectiles.radius[k]))
            }
            None if fired => break,
            None => {}
        }
    }
    let (a, vel, r) = last.expect("the rifle never fired");
    let b = a + vel * DT;
    // Its last tick's path ran through the suit and on into the hull...
    let t = &sim.suits.flight[target.idx()];
    let caps = &frame(FrameId::Corvus).capsules;
    assert!(sweep_capsules(a, b, r, caps, t.pos, t.rot, 0).is_some(), "the shot's path missed the suit");
    assert!(inside_colony(b));
    // ...and it hit the suit.
    let hit = events_since(&sim, from)
        .iter()
        .any(|e| matches!(e, Event::Hit { target: j, .. } if *j as usize == target.idx()));
    assert!(hit, "the hull stopped the shot before the suit");
}
