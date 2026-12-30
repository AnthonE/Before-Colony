//! The hot-path contract: after construction, a busy sector ticks without a single heap operation.
#![allow(clippy::disallowed_types, clippy::disallowed_methods, clippy::disallowed_macros)]
#![cfg(not(target_arch = "wasm32"))]

mod common;

use bc_alloc::CountingAlloc;

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

#[test]
fn busy_sector_ticks_without_allocating() {
    // 64 pilots (32 Altairs with the Orrery engaged, all firing, boosting, swinging sabers) and
    // 256 drones.
    let (mut sim, players) = common::arena(64, 256, 7);
    // Warm up outside the measured region (first contacts, first deaths, respawn paths).
    common::run(&mut sim, &players, 120);
    let mut total = 0;
    let mut ticks = 0;
    for _ in 0..1_000 {
        let t = sim.next_tick();
        let mut cmds = [bc_proto::InputCmd::default(); 64];
        for (k, &id) in players.iter().enumerate() {
            cmds[k] = common::scripted(&sim, id, t);
        }
        let ((), n) = bc_alloc::count(|| {
            for (k, &id) in players.iter().enumerate() {
                sim.set_input(id, cmds[k]);
            }
            sim.step();
        });
        total += n;
        ticks += 1;
    }
    assert_eq!(ticks, 1_000);
    assert!(sim.projectiles.count() > 0 || sim.peak_projectiles > 100, "the fight should be real");
    assert!(sim.events.next_seq() > 1_000, "events should flow: {}", sim.events.next_seq());
    assert!(sim.chunks.count() > 10, "wreckage should pile up: {} chunks", sim.chunks.count());
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn open_space_duels_never_allocate() {
    // The busy sector under `Law::OpenSpace`: its pilots, out past the colony's reach, hit one
    // another as well as the drones (`colony::reach`).
    use bc_proto::PilotKind;
    use bc_proto::events::Event;
    let (mut sim, players) = common::arena(64, 256, 31);
    sim.cfg.law = bc_sim::colony::reach::Law::OpenSpace;
    common::run(&mut sim, &players, 120);
    let (mut total, mut pilot_hits) = (0, 0);
    for _ in 0..600 {
        let t = sim.next_tick();
        let mut cmds = [bc_proto::InputCmd::default(); 64];
        for (k, &id) in players.iter().enumerate() {
            cmds[k] = common::scripted(&sim, id, t);
        }
        let from = sim.events.next_seq();
        let ((), n) = bc_alloc::count(|| {
            for (k, &id) in players.iter().enumerate() {
                sim.set_input(id, cmds[k]);
            }
            sim.step();
        });
        total += n;
        for s in from..sim.events.next_seq() {
            if let Some(Event::Hit { shooter, target, .. }) = sim.events.get(s) {
                let pilot = |i: u16| sim.suits.pilot[usize::from(i)] != PilotKind::Drone;
                pilot_hits += usize::from(pilot(*shooter) && pilot(*target));
            }
        }
    }
    assert!(pilot_hits > 0, "pilots should hit pilots in open space");
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn anime_rules_tick_without_allocating() {
    // The same busy sector under anime flight rules: boost gauges drain and fill back up.
    let (mut sim, players) = common::arena(64, 256, 9);
    sim.cfg.flight = bc_sim::tuning::FlightRules::Anime;
    common::run(&mut sim, &players, 120);
    let (mut total, mut refilled) = (0, 0);
    for _ in 0..600 {
        let t = sim.next_tick();
        let mut cmds = [bc_proto::InputCmd::default(); 64];
        for (k, &id) in players.iter().enumerate() {
            cmds[k] = common::scripted(&sim, id, t);
        }
        let before: Vec<f32> = players.iter().map(|id| sim.suits.flight[id.idx()].propellant).collect();
        let ((), n) = bc_alloc::count(|| {
            for (k, &id) in players.iter().enumerate() {
                sim.set_input(id, cmds[k]);
            }
            sim.step();
        });
        total += n;
        refilled += players
            .iter()
            .zip(&before)
            .filter(|(id, b)| sim.suits.alive.get(id.idx()) && sim.suits.flight[id.idx()].propellant > **b)
            .count();
    }
    assert!(refilled > 100, "the gauges should fill back up: {refilled}");
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn lodestars_duel_without_allocating() {
    // Every Lodestar's blades, twin blades, the fang and the Pincer Strike, among drones.
    let (mut sim, pilots) = common::lodestar_arena(64, 11);
    let mut total = 0;
    for _ in 0..600 {
        let t = sim.next_tick();
        let mut cmds = [bc_proto::InputCmd::default(); 12];
        for (k, pair) in pilots.chunks(2).enumerate() {
            cmds[2 * k] = common::duel_scripted(&sim, pair[0], pair[1], t);
            cmds[2 * k + 1] = common::duel_scripted(&sim, pair[1], pair[0], t);
        }
        let ((), n) = bc_alloc::count(|| {
            for (k, &id) in pilots.iter().enumerate() {
                sim.set_input(id, cmds[k]);
            }
            sim.step();
        });
        total += n;
    }
    let melee = bc_sim::content::WeaponClass::Melee as usize;
    let melee_hits: u32 = pilots.iter().map(|id| sim.stats(id.idx()).hits_by_class[melee]).sum();
    assert!(melee_hits > 0, "the blades should connect");
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn locked_on_pilots_never_allocate() {
    // Thirty duels, every pilot locked on to its foe, among drones.
    let (mut sim, duels) = common::lodestar_crowd(30, 64, 13);
    common::run(&mut sim, &[], 30);
    let mut total = 0;
    for _ in 0..600 {
        let t = sim.next_tick();
        let mut cmds = [bc_proto::InputCmd::default(); 60];
        for (k, &(a, b)) in duels.iter().enumerate() {
            cmds[2 * k] = common::locked_scripted(&sim, a, b, t);
            cmds[2 * k + 1] = common::locked_scripted(&sim, b, a, t);
        }
        let ((), n) = bc_alloc::count(|| {
            for (k, &(a, b)) in duels.iter().enumerate() {
                sim.set_input(a, cmds[2 * k]);
                sim.set_input(b, cmds[2 * k + 1]);
            }
            sim.step();
        });
        total += n;
    }
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn sleepers_never_allocate() {
    // 64 pilots among 256 drones. Every tick a pilot falls asleep, and every third tick a
    // sleeper wakes, well past the cap on sleepers (so the longest asleep are cleared); sleepers
    // are shot down among the fighting; pilots whose suits are gone come back in new ones; the
    // fates are read out every tick. None of it may touch the heap.
    let (mut sim, mut players) = common::arena(64, 256, 9);
    sim.cfg.max_sleepers = 12;
    common::run(&mut sim, &players, 120);
    let mut total = 0;
    let (mut slept, mut woke, mut rejoined, mut fates) = (0u32, 0u32, 0u32, 0u32);
    for n in 0..900usize {
        let t = sim.next_tick();
        let mut cmds = [bc_proto::InputCmd::default(); 64];
        for (k, &id) in players.iter().enumerate() {
            cmds[k] = common::scripted(&sim, id, t);
        }
        let ((), heap) = bc_alloc::count(|| {
            if sim.sleep(players[(n * 7) % 64]) {
                slept += 1;
            }
            if n % 3 == 0 && sim.wake(players[(n * 13) % 64]) {
                woke += 1;
            }
            for (k, id) in players.iter_mut().enumerate() {
                if !sim.suits.valid(*id) {
                    sim.ensure_free_suits(1);
                    if let Some(new) = sim.join(
                        bc_proto::FrameId::Argo,
                        bc_proto::Faction::Colonies,
                        bc_proto::PilotKind::Human,
                    ) {
                        *id = new;
                        rejoined += 1;
                    }
                } else if !sim.is_sleeping(id.idx()) {
                    sim.set_input(*id, cmds[k]);
                }
            }
            sim.step();
            sim.drain_fates(|_| fates += 1);
        });
        total += heap;
    }
    assert!(slept > 300 && woke > 30, "slept {slept}, woke {woke}");
    assert!(fates > 100 && rejoined > 100, "{fates} fates, {rejoined} back in new suits");
    assert!(sim.sleepers() <= 12);
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn riders_never_allocate() {
    use bc_proto::InputCmd;
    use bc_sim::ground::Footing;

    // 128 suits standing on Fornax, Hermit and the rocks they can grip, 64 Antares hunting them
    // with guns and missiles, and 256 drones. The riders walk, run, hop, crouch, dig, let go
    // and are caught again; every 10 ticks one falls asleep where it is, every 30 one wakes, and a
    // rock with riders on it is shattered; some of those asleep go dark. None of it may touch the
    // heap.
    let (mut sim, riders, hunters, broken) = common::rider_crowd(256, 13);
    let mut was: Vec<Footing> = riders.iter().map(|id| sim.footing(id.idx())).collect();
    let (mut grounded, mut aloft, mut catches, mut parked) = (0u32, 0u32, 0u32, 0usize);
    let mut hidden = 0;
    let mut total = 0;
    for n in 0..900u32 {
        let t = sim.next_tick();
        let mut rider_cmds = [InputCmd::default(); 128];
        for (k, id) in riders.iter().enumerate() {
            rider_cmds[k] = common::rider_scripted(&sim, *id, k, t);
        }
        let mut hunter_cmds = [InputCmd::default(); 64];
        for (k, &(id, prey)) in hunters.iter().enumerate() {
            hunter_cmds[k] = common::hunter_scripted(&sim, id, prey, k, t);
        }
        let ((), heap) = bc_alloc::count(|| {
            if n.is_multiple_of(10) {
                sim.sleep(riders[(n as usize / 10 * 13) % 128]);
            }
            if n % 30 == 15 {
                sim.wake(riders[(n as usize / 30 * 13) % 128]);
            }
            if n == 450 {
                sim.field.set_dead(broken, true);
            }
            for (k, id) in riders.iter().enumerate() {
                if sim.suits.valid(*id) && !sim.is_sleeping(id.idx()) {
                    sim.set_input(*id, rider_cmds[k]);
                }
            }
            for (k, &(id, _)) in hunters.iter().enumerate() {
                sim.set_input(id, hunter_cmds[k]);
            }
            sim.step();
        });
        total += heap;
        common::check_invariants(&sim);
        for (k, id) in riders.iter().enumerate() {
            let now = sim.footing(id.idx());
            match now {
                Footing::Grounded => grounded += 1,
                Footing::Aloft => aloft += 1,
                Footing::Free => {}
            }
            if was[k] == Footing::Free && now == Footing::Aloft {
                catches += 1;
            }
            was[k] = now;
        }
        parked = parked.max(sim.parked());
        hidden = hidden.max(sim.n_hidden);
    }
    assert!(grounded > 1_000 && aloft > 100, "{grounded} grounded and {aloft} aloft suit-ticks");
    assert!(catches > 10 && parked > 5, "{catches} catches, {parked} parked at once");
    assert!(hidden > 2, "{hidden} hidden at once");
    let missiles: u32 = hunters.iter().map(|(id, _)| sim.stats(id.idx()).missiles).sum();
    assert!(missiles > 0, "the hunters never let a missile go");
    assert!(sim.field.is_dead(broken));
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn bay_launches_never_allocate() {
    // 64 pilots launched from their bays round the ring, under survival rules: each rides its
    // bay's cradle (firing, which the bay's law clears) until it lets go, a few ticks apart, and
    // is thrown out of its door, flight assist braking off the spin's speed.
    use bc_proto::buttons::{FIRE_PRIMARY, FLIGHT_ASSIST, GRIP};
    use bc_proto::{Faction, FrameId, InputCmd, PilotKind};
    use bc_sim::sim::Loadout;
    use glam::Vec3;
    let mut sim = bc_sim::Sim::new(bc_sim::SimConfig {
        target_drones: 0,
        field_rocks: 0,
        survival: true,
        ..bc_sim::SimConfig::default()
    });
    let mut ids = Vec::new();
    for k in 0..64 {
        let f = [FrameId::Argo, FrameId::Altair, FrameId::Antares][k % 3];
        ids.push(sim.launch(f, Faction::Colonies, PilotKind::Human, &Loadout::full(f)).unwrap());
    }
    let mut total = 0;
    for n in 0..600u32 {
        let t = sim.next_tick();
        let mut cmds = [InputCmd::default(); 64];
        for (k, id) in ids.iter().enumerate() {
            let aim = sim.suits.flight[id.idx()].rot * Vec3::Z;
            let grip = if n < 10 * k as u32 { GRIP } else { 0 };
            let buttons = FLIGHT_ASSIST | FIRE_PRIMARY | grip;
            cmds[k] = InputCmd {
                tick: t,
                view_tick_q4: t << 4,
                aim,
                thrust: [0, 0, 40],
                buttons,
                ..InputCmd::default()
            };
        }
        let ((), heap) = bc_alloc::count(|| {
            for (k, id) in ids.iter().enumerate() {
                sim.set_input(*id, cmds[k]);
            }
            sim.step();
        });
        total += heap;
    }
    let out = ids.iter().filter(|id| !sim.in_bay(id.idx())).count();
    assert_eq!(out, 60, "thrown out, the last four still in their bays");
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn the_colonys_day_answers_without_allocating() {
    let (lit, n) = bc_alloc::count(|| {
        (0..100_000u32).filter(|i| bc_sim::colony::time::day(i * 7, 0.0).daylight > 0.5).count()
    });
    assert!(lit > 1_000, "{lit}");
    assert_eq!(n, 0, "heap operations asking the hour: {n}");
}

#[test]
fn the_street_walks_without_allocating() {
    // 64 walkers (`bc_sim::foot`) in the ring's town, walking, running, turning and jumping down the
    // boulevard and into what's on it for 300 ticks.
    use bc_sim::colony::{deck::RING, town};
    use bc_sim::foot::{DeckGround, Stride, Walker};
    let ground = DeckGround { deck: RING };
    let mut people: Vec<Walker> = (0..64u32)
        .map(|k| {
            let s = town::deck_s(town::CELL * 30.5 + k as f32 * 2.0);
            let facing = glam::Vec3::new(1.0, 0.0, (k % 5) as f32 - 2.0);
            Walker::at(glam::Vec3::new(20.0 + (k % 8) as f32, 0.5, -s), facing)
        })
        .collect();
    let ((), n) = bc_alloc::count(|| {
        for t in 0..300u32 {
            for (k, w) in people.iter_mut().enumerate() {
                let k = k as u32;
                let stride = Stride {
                    forward: [1.0, 0.4, -0.5][((t / 50 + k) % 3) as usize],
                    right: [0.0, 1.0, -0.6, 0.0][((t / 80 + k) % 4) as usize],
                    run: (t + k) % 100 > 50,
                    jump: (t + k).is_multiple_of(60),
                };
                w.turn(0.02, 0.0);
                w.tick(&ground, &stride);
            }
        }
    });
    assert!(people.iter().all(|w| w.feet.is_finite()));
    assert!(people.iter().filter(|w| w.grounded).count() > 32, "on their feet");
    assert_eq!(n, 0, "heap operations walking the street: {n}");
}

#[test]
fn the_cars_drive_without_allocating() {
    // 48 cars (`bc_sim::car`) along the ring's boulevard, driven 900 ticks into whatever's there.
    use bc_sim::car::{Drive, Vehicle};
    use bc_sim::colony::town;
    let mut cars: Vec<Vehicle> = (0..48u32)
        .map(|k| Vehicle::new(town::deck_s(town::CELL * (20.5 + k as f32)), 20.0, k as f32 * 0.7))
        .collect();
    let ((), n) = bc_alloc::count(|| {
        for t in 0..900u32 {
            for (k, v) in cars.iter_mut().enumerate() {
                let k = k as u32;
                let steer = [0.0, 1.0, -0.7][((t / 60 + k) % 3) as usize];
                let throttle = [1.0, 0.5, -1.0, 1.0][((t / 150 + k) % 4) as usize];
                v.tick(&Drive { throttle, steer, handbrake: (t + k) % 200 > 190 });
            }
        }
    });
    assert!(cars.iter().all(|v| v.x.is_finite() && v.s.is_finite()));
    assert_eq!(n, 0, "heap operations driving: {n}");
}

#[test]
fn doomed_suits_ejecting_and_blowing_up_never_allocate() {
    // The busy sector, with pilots' torsos breached now and then: doomed, a third ride it out, a
    // third eject and a third blow themselves up among the drones (`sim::doom`).
    let (mut sim, players) = common::arena(64, 256, 17);
    common::run(&mut sim, &players, 120);
    let (mut total, mut ejected, mut blown) = (0, 0, 0);
    for step in 0..600u32 {
        let t = sim.next_tick();
        let mut cmds = [bc_proto::InputCmd::default(); 64];
        for (k, &id) in players.iter().enumerate() {
            cmds[k] = common::scripted(&sim, id, t);
        }
        let ((), n) = bc_alloc::count(|| {
            for (k, &id) in players.iter().enumerate() {
                let i = id.idx();
                if sim.is_alive(i) && (step + k as u32).is_multiple_of(97) && !sim.doomed(i) {
                    let torso = sim.suits.part_hp[i][bc_proto::Part::Torso as usize];
                    sim.strike(
                        i,
                        bc_proto::Part::Torso,
                        torso * 2.0 + 1.0,
                        i,
                        bc_proto::WeaponKind::BeamCannon,
                    );
                }
                if sim.doomed(i) {
                    match k % 3 {
                        0 => ejected += usize::from(sim.eject(id, false).is_some()),
                        1 => blown += usize::from(sim.eject(id, true).is_some()),
                        _ => {}
                    }
                }
                sim.set_input(id, cmds[k]);
            }
            sim.step();
        });
        total += n;
    }
    assert!(ejected > 0 && blown > 0, "ejected {ejected}, blown {blown}");
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn staggered_suits_never_allocate() {
    // The busy sector, with suits knocked off balance now and then (`sim::stagger`): they tumble,
    // their weapons down, and take direct hits meanwhile.
    let (mut sim, players) = common::arena(64, 256, 23);
    common::run(&mut sim, &players, 120);
    let (mut total, mut staggered) = (0, 0);
    for step in 0..600u32 {
        let t = sim.next_tick();
        let mut cmds = [bc_proto::InputCmd::default(); 64];
        for (k, &id) in players.iter().enumerate() {
            cmds[k] = common::scripted(&sim, id, t);
        }
        let ((), n) = bc_alloc::count(|| {
            for (k, &id) in players.iter().enumerate() {
                let i = id.idx();
                if sim.is_alive(i) && (step + k as u32).is_multiple_of(61) {
                    let push = bc_sim::content::stagger::stability(sim.suits.frame[i]) + 1.0;
                    sim.strike(i, bc_proto::Part::ArmL, push, i, bc_proto::WeaponKind::BeamRifle);
                }
                staggered += usize::from(sim.staggered(i));
                sim.set_input(id, cmds[k]);
            }
            sim.step();
        });
        total += n;
    }
    assert!(staggered > 0, "nobody staggered");
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn the_ward_never_allocates() {
    // Pairs of Coronas and Sagittarii (drones: the Coronas hold their fields up while they fight)
    // under the beam rifles of pilots closing on them, among other drones.
    use bc_proto::{Faction, FrameId, InputCmd, NO_SLOT, PilotKind};
    use glam::{Quat, Vec3};
    let mut sim = bc_sim::Sim::new(bc_sim::SimConfig {
        target_drones: 32,
        field_rocks: 0,
        ..bc_sim::SimConfig::default()
    });
    let mut pilots = Vec::new();
    for k in 0..4 {
        let at = Vec3::new(k as f32 * 300.0, 1_500.0, 0.0);
        for (frame, dx) in [(FrameId::Corona, 0.0), (FrameId::Sagittarius, 18.0)] {
            sim.spawn_at(frame, Faction::Almagest, PilotKind::Drone, at + Vec3::X * dx, Quat::IDENTITY)
                .unwrap();
        }
        let from = at + Vec3::new(0.0, 0.0, 900.0);
        pilots.push(
            sim.spawn_at(
                FrameId::Argo,
                Faction::Colonies,
                PilotKind::Human,
                from,
                Quat::from_rotation_y(std::f32::consts::PI),
            )
            .unwrap(),
        );
    }
    let mut total = 0;
    for _ in 0..600 {
        let t = sim.next_tick();
        let ((), n) = bc_alloc::count(|| {
            for &id in &pilots {
                let p = sim.suits.flight[id.idx()].pos;
                let aim = (Vec3::new(p.x, 1_500.0, 0.0) - p).normalize_or(Vec3::NEG_Z);
                let buttons = if t % 20 < 10 { bc_proto::buttons::FIRE_PRIMARY } else { 0 };
                sim.set_input(
                    id,
                    InputCmd {
                        tick: t,
                        view_tick_q4: t << 4,
                        aim,
                        buttons,
                        lock_target: NO_SLOT,
                        ..InputCmd::default()
                    },
                );
            }
            sim.step();
        });
        total += n;
    }
    let warded: u32 = sim.suits.used.iter().map(|i| sim.stats(i).warded).sum();
    assert!(warded > 0, "the fields should stop beams");
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn the_pilots_condition_never_allocates() {
    // The busy sector, its pilots' condition moving through every one now and then (the session's
    // word, `Sim::set_fed`): each retunes the suit in place.
    use bc_sim::content::body::Fed;
    let (mut sim, players) = common::arena(64, 256, 29);
    common::run(&mut sim, &players, 120);
    let (mut total, mut changed) = (0, 0);
    for step in 0..600u32 {
        let t = sim.next_tick();
        let mut cmds = [bc_proto::InputCmd::default(); 64];
        for (k, &id) in players.iter().enumerate() {
            cmds[k] = common::scripted(&sim, id, t);
        }
        let ((), n) = bc_alloc::count(|| {
            for (k, &id) in players.iter().enumerate() {
                if (step + k as u32).is_multiple_of(37) {
                    let fed = Fed::ALL[(step as usize / 37 + k) % Fed::COUNT];
                    changed += usize::from(sim.set_fed(id, fed));
                }
                sim.set_input(id, cmds[k]);
            }
            sim.step();
        });
        total += n;
    }
    assert!(changed > 0, "no condition changed");
    assert_eq!(total, 0, "heap operations inside the tick: {total}");
}

#[test]
fn the_decks_and_their_buildings_answer_without_allocating() {
    use bc_sim::colony::deck::{BASE, DeckPos, solid};
    use bc_sim::content::base::SITES;
    use bc_sim::foot::{DeckGround, Stride, Walker};
    use glam::Vec3;
    let site = &SITES[0];
    let ground = DeckGround { deck: BASE };
    let door = site.to_walker(Vec3::new(4.5, 0.0, 0.0));
    let mut w = Walker::at(site.to_walker(Vec3::new(4.5, 0.0, -6.0)), door);
    let mut rng = bc_sim::math::Rng::new(9);
    let mut hits = 0;
    let ((), n) = bc_alloc::count(|| {
        // Walkers' boxes all round the hall, and a walker going in at its door.
        for _ in 0..100_000 {
            let p = site.to_walker(Vec3::new(
                rng.signed() * 20.0 + 6.0,
                rng.next_f32() * 8.0,
                rng.signed() * 20.0 + 4.5,
            ));
            hits += u32::from(solid(BASE, p, p + Vec3::new(0.6, 1.8, 0.6)));
        }
        for _ in 0..300 {
            w.yaw = bc_sim::math::atan2(door.x - w.feet.x, door.z - w.feet.z);
            w.tick(&ground, &Stride { forward: 1.0, ..Stride::default() });
        }
        let _ = DeckPos::from_walker(BASE, w.feet).to_colony();
    });
    assert!(hits > 1_000, "only {hits} boxes met the hall");
    assert_eq!(n, 0, "heap operations on the decks: {n}");
}

#[test]
fn the_town_answers_without_allocating() {
    use bc_sim::colony::deck::{RING, solid};
    use bc_sim::colony::town::{self, BlockId, CELLS, COLUMNS, HUB_GATE_S, ROUND};
    use glam::Vec3;
    let mut rng = bc_sim::math::Rng::new(13);
    let (mut hits, mut boxes) = (0u32, 0u32);
    let ((), n) = bc_alloc::count(|| {
        // Walkers' boxes all round the ring (some astride Hub Gate), what the floor is, and every
        // block's buildings.
        for k in 0..100_000 {
            let s = if k % 4 == 0 { HUB_GATE_S + rng.signed() * 50.0 } else { rng.next_f32() * ROUND };
            let x = rng.signed() * 990.0;
            let p = Vec3::new(x, rng.next_f32() * 20.0, -s);
            hits += u32::from(solid(RING, p, p + Vec3::new(0.6, 1.8, 0.6)));
            let _ = town::ground_at(x, town::town_t(s));
        }
        for cell in 0..CELLS {
            for c in 0..COLUMNS {
                town::each_block_box(BlockId::new(cell, c), &mut |_| boxes += 1);
            }
        }
    });
    assert!(hits > 5_000 && boxes > 3_000, "{hits} hits, {boxes} boxes");
    assert_eq!(n, 0, "heap operations in the town: {n}");
}

#[test]
fn the_towns_street_life_answers_without_allocating() {
    use bc_sim::colony::street;
    use bc_sim::colony::town::ROUND;
    use bc_sim::world::COLONY_HALF_WIDTH as HALF;
    let (mut cars, mut people) = (0u32, 0u32);
    let ((), n) = bc_alloc::count(|| {
        for k in 0..200u32 {
            let t0 = k as f32 * 97.0 - 300.0;
            street::each_car(-HALF, HALF, t0, t0 + 600.0, k * 7_919, 0.5, &mut |_| cars += 1);
            street::each_person(-HALF, HALF, t0, t0 + 300.0, k * 7_919, 0.5, &mut |_| people += 1);
        }
        street::each_car(-HALF, HALF, 0.0, ROUND, 1, 0.0, &mut |_| cars += 1);
    });
    assert!(cars > 5_000 && people > 10_000, "{cars} cars, {people} people");
    assert_eq!(n, 0, "heap operations in the town's street life: {n}");
}

#[test]
fn the_towns_roads_census_and_kerbs_answer_without_allocating() {
    use bc_sim::colony::roads::{self, MOST, Waypoint};
    use bc_sim::colony::town::{self, ROUND};
    use bc_sim::colony::{census, street};
    use bc_sim::world::COLONY_HALF_WIDTH as HALF;
    let mut rng = bc_sim::math::Rng::new(29);
    let (mut turns, mut homes, mut parked) = (0usize, 0u32, 0u32);
    let ((), n) = bc_alloc::count(|| {
        // Routes between points anywhere on the floor, either side of Hub Gate.
        let mut out = [Waypoint::default(); MOST];
        for _ in 0..200 {
            let a = (rng.signed() * 990.0, rng.signed() * ROUND);
            let b = (rng.signed() * 990.0, rng.signed() * ROUND);
            turns += roads::route(a, b, &mut out);
        }
        // Who everyone is, and the cars at the kerbs, all round the ring.
        for id in (0..400_000u32).step_by(13) {
            homes += u32::from(census::is_home(census::identity(id).home));
        }
        street::each_parked(-HALF, HALF, -100.0, ROUND, &mut |p| {
            parked += u32::from(street::kerb_at(p.x, p.t) == Some(p.kerb));
        });
        let _ = town::wake_spot(-39.5, 11.0);
    });
    assert!(
        turns > 400 && homes > 20_000 && parked > 10_000,
        "{turns} waypoints, {homes} homes, {parked} cars"
    );
    assert_eq!(n, 0, "heap operations in the town's roads, census and kerbs: {n}");
}
