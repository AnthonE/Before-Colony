//! The colony's people on foot ("the plaza"), kept off the sector's tick like the hangar: the pose
//! each pilot on foot last sent, checked against the floor they're on before anyone else sees it, and
//! who each pilot sees (the people on their floor near them, nearest first).
//!
//! A pose is taken only if it could be: on the pilot's own floor, not inside a wall
//! (`bc_sim::colony::deck::solid`, the walls every client walks into), no further from the last one
//! taken than a running pilot (or a car) could go, and, the first, near where they came in. Anything
//! else isn't passed on.
//!
//! The floors are the base's deck in the hub ([`BASE_DECK`]; `docs/RING.md`, "The base"): out of a
//! bay's airlock onto Bay Row, the first pose near that airlock, on foot only; and the ring's floor,
//! the town ([`RING_DECK`]; `docs/FREE_ROAM.md`): down a spoke's lift to Hub Gate's square, the first
//! pose near its door, on foot or driving a car, out of the town's walls and its canal, all the way
//! round the ring (its `s` wraps). Nobody sees across floors.
//!
//! Each pose relayed carries how much the Watch wants its pilot (`crate::watch`), written here from
//! the server's own heat: a client's pose carries none. And a pilot knocked down (`crate::brawl`) is
//! relayed lying there (`RIDE_DOWN`), from the server's own word: a client's pose that says so is
//! refused, and so is any move of theirs while they're down; once they're up, they've only had the
//! time since to go anywhere. The last poses taken of each pilot are kept a moment
//! ([`Plaza::recent`]), to judge a blow or a car against where everyone was drawn.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use bc_proto::presence::{BASE_DECK, MAX_PEOPLE, PersonPose, PlazaWriter, RIDE_DOWN, RING_DECK};
use bc_sim::colony::deck::{self, BASE, DeckPos, RING};
use bc_sim::colony::town;
use glam::Vec3;

/// Faster than anyone runs (the walker's run is 7 m/s), with room for a late packet on top, m/s.
const MAX_SPEED: f32 = 9.0 * 1.5;
/// Faster than anything drives (a car's top speed is 30 m/s), likewise.
const MAX_DRIVE: f32 = 35.0 * 1.3;
const SLACK: f32 = 2.0;
/// Reach a pilot carries from one pose to the next, s of the fastest they could go, at most. The
/// time since their last pose earns reach (all of it: someone not heard from a minute may be far
/// off), and a move spends it; what's left is carried, up to this. Walking spends less than it
/// earns, so the bank stays full, and covers what a slow page does: one pose repeated between
/// frames, then a frame's walk at once; or a frame's walk sent only once its (seconds-long) render
/// is done, and the next frame's a moment later. Standing still a minute carries no more, and a
/// teleport is refused.
const BANK: f32 = 2.0;
/// Higher than anything in the town stands, m.
const MAX_UP: f32 = 244.0;
/// A pilot's first pose must be this near where they came in, m.
const ARRIVAL: f32 = 150.0;
/// Someone not heard from this long isn't shown, s.
const HIDE: f32 = 5.0;
/// How far a pilot sees others, m.
const NEAR: f32 = 1_500.0;
/// How far a pilot who's down may shift from where they lie, m (rounding, a settling walker).
const DOWN_SLACK: f32 = 0.5;
/// How many of each pilot's last poses taken are kept ([`Plaza::recent`]): over half a second at
/// fifteen a second.
const RECENT_POSES: usize = 12;
/// What became of a pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Taken,
    /// Older than one already taken (reordered).
    Stale,
    /// It couldn't be: not passed on.
    Implausible,
    /// Not on foot anywhere.
    Away,
}

struct Person {
    name: String,
    /// The floor they're on.
    floor: u8,
    /// Where they came onto it: `(s, x)`.
    arrival: (f32, f32),
    pose: Option<PersonPose>,
    /// Their last pose taken on foot, and when: a car taken switches the pose to its wheel in the
    /// frame the client asks, and the pose (a datagram) can beat the ask (the control stream).
    stood: Option<(PersonPose, Instant)>,
    seq: u16,
    heard: Instant,
    /// The sector's tick when they were last heard.
    heard_tick: u32,
    /// Their last poses taken, and when, oldest overwritten first (`recent_at` the next to go).
    recent: [Option<(Instant, PersonPose)>; RECENT_POSES],
    recent_at: usize,
    /// Knocked down (`crate::brawl`): where they fell, their last pose taken before. Every pose of
    /// theirs till they're up is held to it, never to the last (which would let them creep off).
    fell: Option<PersonPose>,
    /// Reach carried from their last pose, s (at most [`BANK`]).
    bank: f32,
    refused: u32,
    /// When a refusal of theirs was last logged.
    said: Option<Instant>,
}

/// Everyone on foot, by client slot, and how many poses were refused, by why.
#[derive(Default)]
pub struct Plaza {
    people: Mutex<HashMap<u16, Person>>,
    refused_by: Mutex<[u32; WHYS.len()]>,
    /// Who the Watch wants, and how much (none: nobody).
    watch: Option<std::sync::Arc<crate::watch::Watch>>,
    /// Who's down on foot (none: nobody ever is).
    brawl: Option<std::sync::Arc<crate::brawl::Brawls>>,
}

/// Why a pose wasn't passed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// Not the pilot's floor.
    Floor,
    /// Inside a wall, or off the floor.
    Wall,
    /// Further from the last one than they could have gone.
    Reach,
    /// A first pose away from where they came in.
    Arrival,
    /// Saying what only the server says of them: knocked down (`RIDE_DOWN`), or a ride there's none of.
    Claim,
    /// Moving while they're down (`crate::brawl`).
    Down,
}

const WHYS: [&str; 6] = ["floor", "wall", "reach", "arrival", "claim", "down"];

/// The reach `me` has by `now`, s: what they carried from their last pose, and the time since.
fn banked(me: &Person, now: Instant) -> f32 {
    me.bank + now.saturating_duration_since(me.heard).as_secs_f32()
}

/// Whether a pose on the base's deck could be: on foot (nothing is ridden or driven there), a thin
/// core of its body out of the deck's walls and its buildings'.
fn on_the_base(p: &PersonPose) -> bool {
    let e = 0.05;
    !p.driving()
        && !deck::solid(
            BASE,
            Vec3::new(p.x - e, p.h + 0.4, -p.s - e),
            Vec3::new(p.x + e, p.h + 1.4, -p.s + e),
        )
}

/// Whether a pose in the ring's town could be: on foot or driving a car, within the ring's round, a thin core of its body out of the town's walls, and not out
/// on the canal's water.
fn in_the_town(p: &PersonPose) -> bool {
    let e = 0.05;
    let round = deck::DECKS[RING as usize].round();
    (-1.0..=round + 1.0).contains(&p.s)
        && (-0.5..=MAX_UP).contains(&p.h)
        && !deck::solid(
            RING,
            Vec3::new(p.x - e, p.h + 0.4, -p.s - e),
            Vec3::new(p.x + e, p.h + 1.4, -p.s + e),
        )
        && town::ground_at(p.x, town::town_t(p.s)) != town::Ground::Water
}

/// How far apart two poses on one floor are over the ground, m: round the ring the short way.
fn apart(a: &PersonPose, b: &PersonPose) -> f32 {
    let ds = if a.floor == RING_DECK { deck::round_from(RING, a.s, b.s) } else { b.s - a.s };
    (b.x - a.x).hypot(ds)
}

/// Whether a pose could be anyone's, by its floor: its body out of the walls (a thin core of it: a
/// step's worth of the walker's box may brush one).
fn possible(p: &PersonPose) -> bool {
    match p.floor {
        BASE_DECK => on_the_base(p),
        RING_DECK => in_the_town(p),
        _ => false,
    }
}

/// The fastest anyone can go getting about as a pose does, m/s: on foot, or in a car.
fn top(p: &PersonPose) -> f32 {
    if p.driving() { MAX_DRIVE } else { MAX_SPEED }
}

impl Plaza {
    /// A plaza that writes the heat `watch` holds on each person into the poses it relays.
    pub fn with_watch(self, watch: std::sync::Arc<crate::watch::Watch>) -> Self {
        Self { watch: Some(watch), ..self }
    }

    /// And that has `brawls` say who's down on foot.
    pub fn with_brawl(self, brawls: std::sync::Arc<crate::brawl::Brawls>) -> Self {
        Self { brawl: Some(brawls), ..self }
    }

    /// How much the Watch wants `id`, as their relayed pose says it.
    fn heat(&self, id: u16) -> u8 {
        self.watch.as_ref().map_or(0, |w| w.level(id))
    }

    /// Whether `id` is down at tick `tick`.
    fn down(&self, id: u16, tick: u32) -> bool {
        self.brawl.as_ref().is_some_and(|b| b.is_down(id, tick))
    }

    /// `pose` of `id` as everyone else is told it at tick `tick`: with the server's heat, and lying
    /// where they fell if they're down.
    fn stamped(&self, id: u16, pose: PersonPose, tick: u32) -> PersonPose {
        let pose = PersonPose { heat: self.heat(id), ..pose };
        if self.down(id, tick) {
            PersonPose { ride: RIDE_DOWN, strike: false, speed: 0.0, running: false, ..pose }
        } else {
            pose
        }
    }

    /// `id` came out of bay `bay`'s airlock onto Bay Row, the base's deck.
    pub fn enter_base(&self, id: u16, name: &str, bay: u8) {
        let out = deck::out_of_the_airlock(bay);
        self.enter_at(id, name, BASE_DECK, (out.s, out.x));
    }

    /// `id` came down a spoke's lift to the ring's town: out of Hub Gate's lift's door.
    pub fn enter_town(&self, id: u16, name: &str) {
        let (x, t) = town::out_of_the_lift(0);
        self.enter_at(id, name, RING_DECK, (town::deck_s(t), x));
    }

    /// Whether `id`, in the town, is on foot within `reach` m of the step out of one of its lifts'
    /// doors (where the plaza last had them; before their first pose, where they came down).
    pub fn at_a_lift(&self, id: u16, reach: f32) -> bool {
        let Ok(all) = self.people.lock() else { return false };
        let Some(me) = all.get(&id).filter(|p| p.floor == RING_DECK) else { return false };
        let Some(p) = me.pose else { return true };
        !p.driving()
            && (0..town::LIFTS).any(|k| {
                let (x, t) = town::out_of_the_lift(k);
                (p.x - x).hypot(deck::round_from(RING, town::deck_s(t), p.s)) <= reach
            })
    }

    /// Which of the town's lifts `id` is on foot within `reach` m of the step out of (where the
    /// plaza last had them; before their first pose, where they came down).
    pub fn lift_at(&self, id: u16, reach: f32) -> Option<u16> {
        let all = self.people.lock().ok()?;
        let me = all.get(&id).filter(|p| p.floor == RING_DECK)?;
        let (x, s) = match me.pose {
            Some(p) if !p.driving() => (p.x, p.s),
            Some(_) => return None,
            None => (me.arrival.1, me.arrival.0),
        };
        (0..town::LIFTS).find(|k| {
            let (lx, t) = town::out_of_the_lift(*k);
            (x - lx).hypot(deck::round_from(RING, town::deck_s(t), s)) <= reach
        })
    }

    /// `id` came onto `floor` at `(s, x)`: the base's deck ([`BASE_DECK`]) or the ring's town
    /// ([`RING_DECK`]). Their first pose must be near there.
    pub fn enter_at(&self, id: u16, name: &str, floor: u8, arrival: (f32, f32)) {
        if let Ok(mut all) = self.people.lock() {
            all.insert(
                id,
                Person {
                    name: name.into(),
                    floor,
                    arrival,
                    pose: None,
                    stood: None,
                    seq: 0,
                    heard: Instant::now(),
                    heard_tick: 0,
                    recent: [None; RECENT_POSES],
                    recent_at: 0,
                    fell: None,
                    bank: 0.0,
                    refused: 0,
                    said: None,
                },
            );
        }
    }

    /// `id` left their floor (up the lift, or for good).
    pub fn leave(&self, id: u16) {
        if let Ok(mut all) = self.people.lock() {
            all.remove(&id);
        }
    }

    /// A pose `id` sent, heard at `now`, when the sector was at tick `tick`.
    pub fn accept(&self, id: u16, seq: u16, pose: PersonPose, now: Instant, tick: u32) -> Verdict {
        let Ok(mut all) = self.people.lock() else { return Verdict::Away };
        let Some(me) = all.get_mut(&id) else { return Verdict::Away };
        // Up since they were last heard from: they've only had the time since to go anywhere.
        let rose =
            self.brawl.as_ref().and_then(|b| b.rose_at(id)).filter(|t| *t > me.heard_tick && *t <= tick);
        if let Some(t) = rose {
            let since = (tick - t) as f32 / bc_sim::TICK_HZ as f32;
            me.bank = 0.0;
            me.heard = now.checked_sub(std::time::Duration::from_secs_f32(since)).unwrap_or(now);
            me.heard_tick = t;
        }
        let down = self.down(id, tick);
        if !down {
            me.fell = None;
        }
        let why = match me.pose {
            _ if pose.floor != me.floor => Some(Why::Floor),
            _ if pose.ride >= RIDE_DOWN => Some(Why::Claim),
            _ if !possible(&pose) => Some(Why::Wall),
            Some(_) if (seq.wrapping_sub(me.seq) as i16) <= 0 => return Verdict::Stale,
            // Down: lying where they fell, on foot, till they're up (held to that spot, not to their
            // last pose: a pose a little on from each last would walk them off).
            Some(last) if down => {
                let fell = *me.fell.get_or_insert(last);
                let still = !pose.driving()
                    && !fell.driving()
                    && apart(&fell, &pose) <= DOWN_SLACK
                    && (pose.h - fell.h).abs() <= DOWN_SLACK;
                (!still).then_some(Why::Down)
            }
            Some(last) => {
                let dt = banked(me, now);
                let moved = |speed: f32| {
                    let reach = speed * dt + SLACK;
                    apart(&last, &pose) <= reach && (pose.h - last.h).abs() <= reach
                };
                // At the wheel no faster than a car goes; into one (from any kerb, or the traffic) and
                // on foot, no faster than anyone runs.
                (!moved(top(&last))).then_some(Why::Reach)
            }
            None => {
                let (s, x) = me.arrival;
                let from = PersonPose { s, x, ..pose };
                (apart(&from, &pose) > ARRIVAL).then_some(Why::Arrival)
            }
        };
        if let Some(why) = why {
            // Said now and then (never where: only why, how far and how long since the last).
            if me.said.is_none_or(|t| now.saturating_duration_since(t).as_secs_f32() > 5.0) {
                me.said = Some(now);
                let dt = banked(me, now);
                let moved = me.pose.map_or(0.0, |l| apart(&l, &pose));
                tracing::info!(
                    slot = id,
                    ?why,
                    moved = moved as u32,
                    dt,
                    refused = me.refused + 1,
                    "a pose not passed on"
                );
            }
            me.refused += 1;
            if let Ok(mut by) = self.refused_by.lock() {
                by[why as usize] += 1;
            }
            // Down, they bank no reach while they lie there.
            if why == Why::Down {
                me.bank = 0.0;
                me.heard = now;
                me.heard_tick = tick;
            }
            return Verdict::Implausible;
        }
        // What the move spent of the bank.
        me.bank = me.pose.map_or(0.0, |last| {
            let speed = top(&last).max(top(&pose));
            (banked(me, now) - apart(&last, &pose) / speed).clamp(0.0, BANK)
        });
        me.pose = Some(pose);
        if !pose.driving() {
            me.stood = Some((pose, now));
        }
        me.recent[me.recent_at] = Some((now, pose));
        me.recent_at = (me.recent_at + 1) % RECENT_POSES;
        me.seq = seq;
        me.heard = now;
        me.heard_tick = tick;
        Verdict::Taken
    }

    /// Whether `id` could stand at `there` by the plaza's own limits, from their last pose taken: on
    /// their floor and out of its walls ([`possible`]; a
    /// striker's word of where they swung from, `crate::brawl::claimed`).
    pub fn could_step(&self, id: u16, there: &PersonPose) -> bool {
        let Ok(all) = self.people.lock() else { return false };
        let Some(me) = all.get(&id) else { return false };
        me.pose.is_some() && there.floor == me.floor && possible(there)
    }

    /// `id`'s poses taken within `within` of `now`, newest first, each with when it was heard.
    pub fn recent(&self, id: u16, within: std::time::Duration, now: Instant) -> Vec<(Instant, PersonPose)> {
        let Ok(all) = self.people.lock() else { return Vec::new() };
        let Some(me) = all.get(&id) else { return Vec::new() };
        let mut out: Vec<(Instant, PersonPose)> = me
            .recent
            .iter()
            .flatten()
            .filter(|(at, _)| now.saturating_duration_since(*at) <= within)
            .copied()
            .collect();
        out.sort_by_key(|a| std::cmp::Reverse(a.0));
        out
    }

    /// Whether anyone on the same floor as `id` (but `id` and `but`), heard from lately, is within `reach` m of `(x, s)` by their last pose: a pilot who saw what
    /// happened there.
    pub fn others_near(&self, id: u16, but: u16, (x, s): (f32, f32), reach: f32, now: Instant) -> bool {
        let Ok(all) = self.people.lock() else { return false };
        let Some(floor) = all.get(&id).map(|p| p.floor) else { return false };
        let at = PersonPose { floor, x, s, ..PersonPose::default() };
        all.iter().any(|(k, p)| {
            *k != id
                && *k != but
                && p.floor == floor
                && now.saturating_duration_since(p.heard).as_secs_f32() < HIDE
                && p.pose.is_some_and(|q| apart(&at, &q) <= reach)
        })
    }

    /// The people `viewer` sees, into their plaza datagram: on their floor, heard from lately and
    /// near them, nearest first, each pose as the server has it (its heat, and whether they're down:
    /// never what came with it). Their slots go into `shown`.
    pub fn fill(&self, viewer: u16, now: Instant, tick: u32, w: &mut PlazaWriter<'_>, shown: &mut Vec<u16>) {
        shown.clear();
        let Ok(all) = self.people.lock() else { return };
        let Some(me) = all.get(&viewer) else { return };
        let (s, x) = me.pose.map_or(me.arrival, |p| (p.s, p.x));
        let here = PersonPose { floor: me.floor, s, x, ..PersonPose::default() };
        let mut near: Vec<(f32, u16, f32, PersonPose)> = all
            .iter()
            .filter(|(id, p)| **id != viewer && p.floor == me.floor)
            .filter_map(|(id, p)| {
                let pose = p.pose?;
                let age = now.saturating_duration_since(p.heard).as_secs_f32();
                let d = apart(&here, &pose);
                (age < HIDE && d < NEAR).then_some((d, *id, age, pose))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, id, age, pose) in near.into_iter().take(MAX_PEOPLE) {
            if !w.push(id, age, &self.stamped(id, pose, tick)) {
                break;
            }
            shown.push(id);
        }
    }

    /// Who hears `id` talk through the air (`crate::voice`): the people on their floor within
    /// `range` m of them (up and down too), heard from lately, nearest first, into `out`. Never
    /// `id`. Someone who hasn't sent a pose
    /// yet is where they came in.
    pub fn near(&self, id: u16, range: f32, now: Instant, out: &mut Vec<u16>) {
        out.clear();
        let Ok(all) = self.people.lock() else { return };
        let Some(me) = all.get(&id) else { return };
        let at = |p: &Person| match p.pose {
            Some(q) => (q.s, q.x, q.h.max(0.0)),
            None => (p.arrival.0, p.arrival.1, 0.0),
        };
        let (s, x, h) = at(me);
        let ring = me.floor == RING_DECK;
        let mut near: Vec<(f32, u16)> = all
            .iter()
            .filter(|(k, p)| **k != id && p.floor == me.floor)
            .filter(|(_, p)| now.saturating_duration_since(p.heard).as_secs_f32() < HIDE)
            .filter_map(|(k, p)| {
                let (ps, px, ph) = at(p);
                let ds = if ring { deck::round_from(RING, s, ps) } else { ps - s };
                let d = (px - x).hypot(ds).hypot(ph - h);
                (d <= range).then_some((d, *k))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        out.extend(near.into_iter().map(|(_, k)| k));
    }

    /// Where `id` was last seen to be (their last pose taken), if they're on foot.
    pub fn pose_of(&self, id: u16) -> Option<PersonPose> {
        self.people.lock().ok()?.get(&id)?.pose
    }

    /// Where `id` stood for a car they ask to take: their pose, or if that's at a wheel already,
    /// their last on foot if it was taken within `within` of `now` (the client is at the wheel in
    /// the frame it asks, and that pose can arrive before the ask).
    pub fn stood_for(&self, id: u16, within: std::time::Duration, now: Instant) -> Option<PersonPose> {
        let all = self.people.lock().ok()?;
        let me = all.get(&id)?;
        let pose = me.pose?;
        if !pose.driving() {
            return Some(pose);
        }
        match me.stood {
            Some((stood, at)) if now.saturating_duration_since(at) <= within => Some(stood),
            _ => Some(pose),
        }
    }

    /// Where `id` is in the colony's own frame; before their first pose, where they came in. `None` if
    /// they're not on foot out of their bay.
    pub fn where_is(&self, id: u16) -> Option<Vec3> {
        let all = self.people.lock().ok()?;
        let me = all.get(&id)?;
        let (s, x, h) = match me.pose {
            Some(p) => (p.s, p.x, p.h.max(0.0)),
            None => (me.arrival.0, me.arrival.1, 0.0),
        };
        let deck = if me.floor == BASE_DECK { BASE } else { RING };
        Some(DeckPos::new(deck, x, s, h).to_colony())
    }

    /// `id`'s name, as they came down.
    pub fn name(&self, id: u16) -> Option<String> {
        self.people.lock().ok()?.get(&id).map(|p| p.name.clone())
    }

    /// For `/status`: how many poses have been refused, by why.
    pub fn refused_by(&self) -> Vec<(&'static str, u32)> {
        let by = self.refused_by.lock().map(|b| *b).unwrap_or_default();
        WHYS.iter().zip(by).map(|(w, n)| (*w, n)).collect()
    }

    /// For `/status`: how many pilots are out on the base's deck (no positions; [`Plaza::in_town`] has
    /// the town's), and how many poses have been refused.
    pub fn counts(&self) -> (usize, u32) {
        let Ok(all) = self.people.lock() else { return (0, 0) };
        let base = all.values().filter(|p| p.floor == BASE_DECK).count();
        (base, all.values().map(|p| p.refused).sum())
    }

    /// Where everyone down in the ring's town is on its floor, `(id, x, s)`: their last pose taken,
    /// or before it where they came down (`crate::street`'s sight and interest).
    pub fn in_town_at(&self) -> Vec<(u16, f32, f32)> {
        let Ok(all) = self.people.lock() else { return Vec::new() };
        all.iter()
            .filter(|(_, p)| p.floor == RING_DECK)
            .map(|(id, p)| p.pose.map_or((*id, p.arrival.1, p.arrival.0), |q| (*id, q.x, q.s)))
            .collect()
    }

    /// The last pose taken of everyone down in the ring's town who's sent one (`crate::street`'s
    /// step: who's driving where, how fast).
    pub fn town_poses(&self) -> Vec<PersonPose> {
        let Ok(all) = self.people.lock() else { return Vec::new() };
        all.values().filter(|p| p.floor == RING_DECK).filter_map(|p| p.pose).collect()
    }

    /// For `/status`: how many pilots are down in the ring's town (no positions).
    pub fn in_town(&self) -> usize {
        self.people.lock().map_or(0, |all| all.values().filter(|p| p.floor == RING_DECK).count())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use bc_proto::MAX_DATAGRAM;
    use bc_proto::presence::{PlazaReader, RIDE_CAR};

    fn at(floor: u8, s: f32, x: f32) -> PersonPose {
        PersonPose { floor, x, s, grounded: true, ..PersonPose::default() }
    }

    /// On the boulevard's carriageway in the town, `(s, x)`: open road on along `s`.
    fn road() -> (f32, f32) {
        (town::deck_s(town::CELL * 30.5), 20.0)
    }

    fn seen(plaza: &Plaza, viewer: u16, now: Instant) -> Vec<(u16, PersonPose)> {
        seen_at(plaza, viewer, now, 0)
    }

    fn seen_at(plaza: &Plaza, viewer: u16, now: Instant, tick: u32) -> Vec<(u16, PersonPose)> {
        let mut buf = [0u8; MAX_DATAGRAM];
        let mut w = PlazaWriter::new(&mut buf, 1, Some(RING_DECK));
        let mut shown = Vec::new();
        plaza.fill(viewer, now, tick, &mut w, &mut shown);
        let n = w.finish();
        let mut r = PlazaReader::new(&buf[..n]).unwrap();
        let mut out = Vec::new();
        while let Some((id, _, p)) = r.next_person() {
            out.push((id, p));
        }
        assert_eq!(out.iter().map(|(id, _)| *id).collect::<Vec<_>>(), shown);
        out
    }

    #[test]
    fn people_in_the_town_walk_and_see_each_other() {
        let plaza = Plaza::default();
        let t0 = Instant::now();
        let (s, x) = road();
        plaza.enter_at(1, "Kai", RING_DECK, (s, x));
        plaza.enter_at(2, "Nico", RING_DECK, (s, x));
        assert_eq!(plaza.accept(1, 1, at(RING_DECK, s + 2.0, x), t0, 0), Verdict::Taken);
        assert_eq!(plaza.accept(2, 1, at(RING_DECK, s + 2.0, x + 3.0), t0, 0), Verdict::Taken);
        let me = seen(&plaza, 1, t0);
        assert_eq!(me.len(), 1);
        assert_eq!(me[0].0, 2);
        // A second's walk is fine; a reordered packet is dropped.
        let t1 = t0 + Duration::from_secs(1);
        assert_eq!(plaza.accept(2, 3, at(RING_DECK, s + 9.0, x + 3.0), t1, 0), Verdict::Taken);
        assert_eq!(plaza.accept(2, 2, at(RING_DECK, s + 5.0, x + 3.0), t1, 0), Verdict::Stale);
        assert!((seen(&plaza, 1, t1)[0].1.s - (s + 9.0)).abs() < 0.01);
        assert_eq!(plaza.in_town(), 2);
        plaza.leave(2);
        assert!(seen(&plaza, 1, t1).is_empty());
    }

    #[test]
    fn a_slow_client_repeating_its_pose_between_frames_isnt_refused() {
        let plaza = Plaza::default();
        let t0 = Instant::now();
        let (s, x) = road();
        plaza.enter_at(1, "Hilde", RING_DECK, (s, x));
        assert_eq!(plaza.accept(1, 1, at(RING_DECK, s, x), t0, 0), Verdict::Taken);
        // At under 1 fps: the same pose at 15 Hz for 1.5 s, then the next frame's 7 m run at once.
        let mut seq = 1;
        for i in 1..=22 {
            seq += 1;
            let t = t0 + Duration::from_millis(i * 67);
            assert_eq!(plaza.accept(1, seq, at(RING_DECK, s, x), t, 0), Verdict::Taken);
        }
        let t1 = t0 + Duration::from_millis(1_550);
        assert_eq!(plaza.accept(1, seq + 1, at(RING_DECK, s + 7.0, x), t1, 0), Verdict::Taken);
        // Standing still a minute doesn't earn a long jump.
        for i in 1..=900 {
            seq += 1;
            let t = t1 + Duration::from_millis(i * 67);
            assert_eq!(plaza.accept(1, seq + 1, at(RING_DECK, s + 7.0, x), t, 0), Verdict::Taken);
        }
        let t2 = t1 + Duration::from_millis(900 * 67 + 67);
        assert_eq!(plaza.accept(1, seq + 2, at(RING_DECK, s + 207.0, x), t2, 0), Verdict::Implausible);
    }

    #[test]
    fn a_page_that_sends_its_walk_late_and_then_at_once_isnt_refused() {
        let plaza = Plaza::default();
        let t0 = Instant::now();
        let (s, x) = road();
        plaza.enter_at(1, "Sally", RING_DECK, (s, x));
        assert_eq!(plaza.accept(1, 1, at(RING_DECK, s, x), t0, 0), Verdict::Taken);
        // A second's walk each frame, its pose leaving when the frame's render is done: a long
        // render, then a short one, and the two poses arrive a tenth of a second apart.
        let mut seq = 1;
        let mut t = t0;
        let mut ahead = 0.0;
        for k in 0..20 {
            seq += 1;
            ahead += 6.0;
            t += Duration::from_millis(if k % 2 == 0 { 1_900 } else { 120 });
            assert_eq!(plaza.accept(1, seq, at(RING_DECK, s + ahead, x), t, 0), Verdict::Taken, "frame {k}");
        }
        // But not faster than anyone goes, for long: 20 m a frame at 15 frames a second.
        let refused = (0..30).filter(|_| {
            seq += 1;
            ahead += 20.0;
            t += Duration::from_millis(67);
            plaza.accept(1, seq, at(RING_DECK, s + ahead, x), t, 0) == Verdict::Implausible
        });
        assert!(refused.count() > 20);
    }

    #[test]
    fn a_teleport_a_wall_or_another_floor_isnt_passed_on() {
        let plaza = Plaza::default();
        let t0 = Instant::now();
        let (s, x) = road();
        plaza.enter_at(1, "Tomas", RING_DECK, (s, x));
        // Far from where they came in.
        assert_eq!(plaza.accept(1, 1, at(RING_DECK, s + 2_000.0, x), t0, 0), Verdict::Implausible);
        assert_eq!(plaza.accept(1, 2, at(RING_DECK, s + 2.0, x), t0, 0), Verdict::Taken);
        // A kilometre in a tenth of a second.
        let t1 = t0 + Duration::from_millis(100);
        assert_eq!(plaza.accept(1, 3, at(RING_DECK, s + 1_000.0, x), t1, 0), Verdict::Implausible);
        // Another floor.
        assert_eq!(plaza.accept(1, 4, at(BASE_DECK, 1_256.6, -1_299.5), t1, 0), Verdict::Implausible);
        assert_eq!(plaza.counts().1, 3);
        // Someone never on foot.
        assert_eq!(plaza.accept(9, 1, at(RING_DECK, s, x), t1, 0), Verdict::Away);
    }

    #[test]
    fn only_the_strip_and_the_near_are_shown() {
        let plaza = Plaza::default();
        let t0 = Instant::now();
        let (s, x) = road();
        plaza.enter_at(1, "Rafi", RING_DECK, (s, x));
        plaza.accept(1, 1, at(RING_DECK, s, x), t0, 0);
        plaza.enter_base(2, "Lin", 1);
        let out = deck::out_of_the_airlock(1);
        assert_eq!(plaza.accept(2, 1, at(BASE_DECK, out.s, out.x), t0, 0), Verdict::Taken);
        assert!(seen(&plaza, 1, t0).is_empty(), "another floor");
        // Quiet for longer than HIDE: not shown.
        plaza.enter_at(3, "Viktor", RING_DECK, (s, x));
        plaza.accept(3, 1, at(RING_DECK, s + 1.0, x), t0, 0);
        assert_eq!(seen(&plaza, 1, t0).len(), 1);
        assert!(seen(&plaza, 1, t0 + Duration::from_secs(6)).is_empty());
        assert_eq!(plaza.name(3).as_deref(), Some("Viktor"));
        assert_eq!((plaza.in_town(), plaza.counts().0), (2, 1));
    }

    #[test]
    fn a_pilot_knocked_down_lies_still_is_seen_lying_and_once_up_has_only_had_the_time_since() {
        use bc_sim::colony::brawl::DOWN_TICKS;
        let brawls = std::sync::Arc::new(crate::brawl::Brawls::default());
        let plaza = Plaza::default().with_brawl(brawls.clone());
        let t0 = Instant::now();
        let (x, t) = town::out_of_the_lift(0);
        let gate = town::deck_s(t);
        let in_town = |dx: f32, ds: f32| at(RING_DECK, gate + ds, x + dx);
        plaza.enter_town(1, "Maren");
        plaza.enter_town(2, "Pagan");
        let tick = 3_000;
        assert_eq!(plaza.accept(1, 1, in_town(0.0, 0.0), t0, tick), Verdict::Taken);
        assert_eq!(plaza.accept(2, 1, in_town(-3.0, 2.0), t0, tick), Verdict::Taken);
        // Nobody says they're down but the server.
        let claim = PersonPose { ride: RIDE_DOWN, ..in_town(0.0, 0.0) };
        let t1 = t0 + Duration::from_millis(100);
        assert_eq!(plaza.accept(1, 2, claim, t1, tick + 3), Verdict::Implausible);
        assert_eq!(plaza.accept(1, 2, PersonPose { ride: 3, ..claim }, t1, tick + 3), Verdict::Implausible);
        assert!(seen_at(&plaza, 2, t1, tick + 3).iter().all(|(_, p)| !p.down()));
        // Knocked down: everyone sees them lying there; they lie still, and can't walk off.
        brawls.enter(1, 100, 0, tick);
        brawls.run_down(1, 2, "Pagan", tick + 5);
        let t2 = t0 + Duration::from_secs(1);
        let lying = seen_at(&plaza, 2, t2, tick + 30);
        assert!(lying.iter().any(|(id, p)| *id == 1 && p.down() && p.speed == 0.0), "{lying:?}");
        assert_eq!(plaza.accept(1, 3, in_town(0.2, 0.0), t2, tick + 30), Verdict::Taken);
        let t3 = t2 + Duration::from_secs(10);
        assert!(possible(&in_town(-5.0, 0.0)), "the square's open there");
        assert_eq!(plaza.accept(1, 4, in_town(-5.0, 0.0), t3, tick + 330), Verdict::Implausible);
        assert_eq!(plaza.refused_by().iter().find(|(w, _)| *w == "down").map(|(_, n)| *n), Some(1));
        // Their own poses, for judging blows: the ones taken, newest first.
        let mine = plaza.recent(1, Duration::from_secs(60), t3);
        assert_eq!(mine.len(), 2);
        assert!(mine[0].0 > mine[1].0 && (mine[0].1.x - (x + 0.2)).abs() < 0.01);
        // Up after their time, gone a second since without a word: only a second's reach.
        let up = tick + 5 + DOWN_TICKS;
        let t4 = t3 + Duration::from_secs(30);
        let far = (0..80)
            .map(|k| in_town(-25.0 - k as f32, 0.0))
            .find(possible)
            .expect("open ground 25 m off and more");
        assert_eq!(plaza.accept(1, 5, far, t4, up + 30), Verdict::Implausible);
        assert_eq!(plaza.accept(1, 5, in_town(-5.0, 0.0), t4, up + 30), Verdict::Taken);
        assert!(seen_at(&plaza, 2, t4, up + 30).iter().all(|(_, p)| !p.down()));
        // Who saw it: another pilot near (heard from lately), not the two of them.
        assert!(!plaza.others_near(1, 3, (x - 3.0, gate + 2.0), 5.0, t4), "Pagan's gone quiet");
        assert_eq!(plaza.accept(2, 2, in_town(-3.0, 2.0), t4, up + 30), Verdict::Taken);
        assert!(plaza.others_near(1, 3, (x - 3.0, gate + 2.0), 5.0, t4));
        assert!(!plaza.others_near(1, 2, (x - 3.0, gate + 2.0), 5.0, t4));
    }

    #[test]
    fn a_pilot_down_cant_creep_off_a_little_at_a_time_or_float_up() {
        let brawls = std::sync::Arc::new(crate::brawl::Brawls::default());
        let plaza = Plaza::default().with_brawl(brawls.clone());
        let t0 = Instant::now();
        let (x, t) = town::out_of_the_lift(0);
        let gate = town::deck_s(t);
        let in_town = |dx: f32| at(RING_DECK, gate, x + dx);
        plaza.enter_town(1, "Maren");
        plaza.enter_town(2, "Pagan");
        let tick = 3_000;
        assert_eq!(plaza.accept(1, 1, in_town(0.0), t0, tick), Verdict::Taken);
        assert_eq!(plaza.accept(2, 1, in_town(-3.0), t0, tick), Verdict::Taken);
        brawls.enter(1, 100, 0, tick);
        brawls.run_down(1, 2, "Pagan", tick + 1);
        // Twenty poses, each 0.4 m on from the last (off across the square) and a fifteenth of a
        // second after it, and one a little up: they lie where they fell.
        assert!(possible(&in_town(-5.0)), "the square's open there");
        let mut seq = 2;
        for k in 1..=20u16 {
            let now = t0 + Duration::from_millis(67 * u64::from(k));
            let pose = in_town(-0.4 * f32::from(k));
            if possible(&pose) {
                plaza.accept(1, seq, pose, now, tick + 2 * u32::from(k));
            }
            seq += 1;
        }
        let now = t0 + Duration::from_millis(67 * 21);
        plaza.accept(1, seq, PersonPose { h: 0.45, ..in_town(-0.3) }, now, tick + 44);
        plaza.accept(1, seq + 1, PersonPose { h: 1.5, ..in_town(0.0) }, now, tick + 45);
        // Seen lying, and where they're seen is within a hand of where they fell.
        let lying = seen_at(&plaza, 2, now, tick + 46);
        assert!(lying.iter().any(|(id, p)| *id == 1 && p.down()), "{lying:?}");
        let me = plaza.pose_of(1).expect("where they are");
        let still = (me.x - x).abs() <= DOWN_SLACK && (me.s - gate).abs() <= DOWN_SLACK;
        assert!(still && me.h.abs() <= DOWN_SLACK, "{me:?}");
    }

    #[test]
    fn down_in_the_town_pilots_walk_and_drive_round_the_ring_and_see_each_other_across_its_seam() {
        let plaza = Plaza::default();
        let t0 = Instant::now();
        let round = deck::DECKS[RING as usize].round();
        let in_town = |x: f32, s: f32| at(RING_DECK, s, x);
        let (x, t) = town::out_of_the_lift(0);
        let gate = town::deck_s(t);
        plaza.enter_town(1, "Maren");
        plaza.enter_town(2, "Pagan");
        plaza.enter_base(3, "Major Ines", 1);
        // A first pose away from Hub Gate's lift isn't where they came down; by its door is.
        assert_eq!(plaza.accept(1, 1, in_town(x, gate + 900.0), t0, 0), Verdict::Implausible);
        assert_eq!(plaza.accept(1, 1, in_town(x, gate), t0, 0), Verdict::Taken);
        assert_eq!(plaza.accept(2, 1, in_town(x - 3.0, gate + 2.0), t0, 0), Verdict::Taken);
        assert!(plaza.at_a_lift(1, 8.0) && plaza.at_a_lift(2, 8.0) && !plaza.at_a_lift(3, 8.0));
        // Each sees the other, and nobody on Bay Row; nor does Bay Row see them.
        assert_eq!(seen(&plaza, 1, t0).iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![2]);
        assert!(
            plaza.accept(
                3,
                1,
                at(BASE_DECK, deck::out_of_the_airlock(1).s, deck::out_of_the_airlock(1).x),
                t0,
                0
            ) == Verdict::Taken
        );
        assert!(seen(&plaza, 3, t0).is_empty());
        // A walk; a teleport; a wall; the canal's water.
        let t1 = t0 + Duration::from_secs(1);
        assert_eq!(plaza.accept(1, 2, in_town(x - 5.0, gate), t1, 0), Verdict::Taken);
        assert_eq!(plaza.accept(1, 3, in_town(x - 5.0, gate + 400.0), t1, 0), Verdict::Implausible);
        assert!(!possible(&in_town(0.5 * (town::CANAL.0 + town::CANAL.1), town::deck_s(town::CELL * 30.5))));
        let mut wall = None;
        town::each_block_box(town::BlockId::new(31, 7), &mut |b| wall = wall.or(Some(b)));
        let b = wall.expect("a building");
        assert!(!possible(&in_town(0.5 * (b.x0 + b.x1), town::deck_s(0.5 * (b.t0 + b.t1)))));
        assert!(!plaza.at_a_lift(1, 3.0), "five metres off its step");
        // Into a car from the street, and off down the boulevard at a car's
        // pace: too fast on foot, fine at the wheel.
        let driving = |x: f32, s: f32| PersonPose { ride: RIDE_CAR, ..in_town(x, s) };
        let t2 = t1 + Duration::from_secs(1);
        assert_eq!(plaza.accept(2, 2, in_town(x - 3.0, gate + 62.0), t2, 0), Verdict::Implausible);
        assert_eq!(plaza.accept(2, 2, driving(x - 3.0, gate + 4.0), t2, 0), Verdict::Taken);
        assert!(!plaza.at_a_lift(2, 8.0), "at the wheel");
        let t3 = t2 + Duration::from_secs(1);
        assert_eq!(plaza.accept(2, 3, driving(20.0, gate + 20.0), t3, 0), Verdict::Taken);
        let t4 = t3 + Duration::from_secs(1);
        assert_eq!(plaza.accept(2, 4, driving(20.0, gate + 45.0), t4, 0), Verdict::Taken);
        // Across the deck's seam: 6 m apart either side of where `s` wraps, each sees the other, and
        // a step across it is a step.
        plaza.enter_at(4, "Rafi", RING_DECK, (round - 3.0, 20.0));
        plaza.enter_at(5, "Lin", RING_DECK, (3.0, 20.0));
        assert_eq!(plaza.accept(4, 1, in_town(20.0, round - 3.0), t4, 0), Verdict::Taken);
        assert_eq!(plaza.accept(5, 1, in_town(20.0, 3.0), t4, 0), Verdict::Taken);
        assert_eq!(seen(&plaza, 4, t4).iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![5]);
        let t5 = t4 + Duration::from_secs(1);
        assert_eq!(plaza.accept(4, 2, in_town(20.0, 1.0), t5, 0), Verdict::Taken, "across the seam");
        // Where Maren is, in the colony's own frame, is on the ring's floor.
        let here = plaza.where_is(1).expect("in the town");
        let back = deck::deck_at(here).expect("over the ring's floor");
        assert_eq!(back.deck, RING);
        assert!((back.x - (x - 5.0)).abs() < 0.05 && (back.s - gate).abs() < 0.05, "{back:?}");
        // Counted apart from the base's.
        assert_eq!((plaza.in_town(), plaza.counts().0), (4, 1));
    }

    #[test]
    fn out_on_bay_row_pilots_walk_the_base_deck_and_see_only_each_other() {
        use bc_sim::content::base::SITES;
        let plaza = Plaza::default();
        let t0 = Instant::now();
        let on_deck = |p: DeckPos| at(BASE_DECK, p.s, p.x);
        // Two pilots out of bays 1's and 2's airlocks; one down in the town.
        plaza.enter_base(1, "Maren", 1);
        plaza.enter_base(2, "Pagan", 2);
        plaza.enter_town(3, "Major Ines");
        assert_eq!(plaza.accept(1, 1, on_deck(deck::out_of_the_airlock(1)), t0, 0), Verdict::Taken);
        // Out of bay 2's airlock, a first pose by bay 40's isn't where they came out.
        assert_eq!(plaza.accept(2, 1, on_deck(deck::out_of_the_airlock(40)), t0, 0), Verdict::Implausible);
        assert_eq!(plaza.accept(2, 2, on_deck(deck::out_of_the_airlock(2)), t0, 0), Verdict::Taken);
        let (x, t) = town::out_of_the_lift(0);
        let s = town::deck_s(t);
        assert_eq!(plaza.accept(3, 1, at(RING_DECK, s, x), t0, 0), Verdict::Taken);
        // A pose in the town from someone on the deck isn't theirs; nor is one driving there.
        let t1 = t0 + Duration::from_millis(200);
        assert_eq!(plaza.accept(1, 2, at(RING_DECK, s, x), t1, 0), Verdict::Implausible);
        let driving = PersonPose { ride: RIDE_CAR, ..on_deck(deck::out_of_the_airlock(1)) };
        assert_eq!(plaza.accept(1, 3, driving, t1, 0), Verdict::Implausible);
        // Across Bay Row to the test hall's front: taken; into one of its walls: not.
        let site = &SITES[0];
        let front = site.to_walker(Vec3::new(4.5, 0.0, -1.0));
        let t2 = t0 + Duration::from_secs(3);
        assert_eq!(plaza.accept(1, 4, on_deck(DeckPos::from_walker(BASE, front)), t2, 0), Verdict::Taken);
        let mut wall = None;
        site.each_solid(&mut |b| {
            if b.max.y - b.min.y > 2.0 && b.min.y < 0.5 {
                wall.get_or_insert((b.min + b.max) * 0.5);
            }
        });
        let wall = DeckPos::from_walker(BASE, wall.expect("a wall").with_y(0.0));
        let t3 = t2 + Duration::from_millis(800);
        assert_eq!(plaza.accept(1, 5, on_deck(wall), t3, 0), Verdict::Implausible, "in the hall's wall");
        // Maren sees Pagan (on the deck), not Major Ines (in the town).
        let mut buf = [0u8; MAX_DATAGRAM];
        let mut w = PlazaWriter::new(&mut buf, 1, Some(BASE_DECK));
        let mut shown = Vec::new();
        plaza.fill(1, t3, 0, &mut w, &mut shown);
        assert_eq!(shown, vec![2]);
        // Where Maren is, in the colony's own frame, is on the deck by the hall.
        let here = plaza.where_is(1).unwrap();
        let back = deck::deck_at(here).expect("over the deck");
        assert_eq!(back.deck, BASE);
        assert!((back.walker() - front).length() < 0.05, "{back:?}");
        let (city, by_strip, _, base) = plaza.counts();
        assert_eq!((city, by_strip, base), (1, [1, 0, 0], 2));
    }

    #[test]
    fn a_voice_carries_to_the_people_on_its_floor_within_its_reach_and_across_the_rings_seam() {
        let plaza = Plaza::default();
        let t0 = Instant::now();
        let in_town = |x: f32, s: f32| at(RING_DECK, s, x);
        let (x, t) = town::out_of_the_lift(0);
        let gate = town::deck_s(t);
        for (id, name) in [(1, "Maren"), (2, "Pagan"), (3, "Ines"), (4, "Viktor")] {
            plaza.enter_town(id, name);
        }
        plaza.enter_base(5, "Bo", 1);
        assert_eq!(plaza.accept(1, 1, in_town(x, gate), t0, 0), Verdict::Taken);
        assert_eq!(plaza.accept(2, 1, in_town(x - 6.0, gate + 8.0), t0, 0), Verdict::Taken);
        assert_eq!(plaza.accept(3, 1, in_town(x, gate + 40.0), t0, 0), Verdict::Taken);
        // Viktor hasn't sent a pose: he's where he came down, by the lift.
        let mut out = Vec::new();
        plaza.near(1, 30.0, t0, &mut out);
        assert_eq!(out, vec![4, 2], "nearest first; never Maren, nor Ines 40 m off, nor Bay Row");
        plaza.near(3, 30.0, t0, &mut out);
        assert!(out.is_empty(), "{out:?}");
        plaza.near(5, 30.0, t0, &mut out);
        assert!(out.is_empty(), "Bay Row hears only Bay Row");
        // Someone not heard from in a while hears nothing more.
        let late = t0 + Duration::from_secs_f32(HIDE + 0.5);
        assert_eq!(plaza.accept(1, 2, in_town(x, gate + 0.5), late, 0), Verdict::Taken);
        plaza.near(1, 30.0, late, &mut out);
        assert!(out.is_empty(), "{out:?}");
        // Across the ring's seam, the short way round.
        let round = deck::DECKS[RING as usize].round();
        let seam = Plaza::default();
        seam.enter_at(1, "Maren", RING_DECK, (1.0, x));
        seam.enter_at(2, "Pagan", RING_DECK, (round - 2.0, x));
        seam.near(1, 30.0, t0, &mut out);
        assert_eq!(out, vec![2]);
        assert!(seam.where_is(9).is_none());
        seam.near(9, 30.0, t0, &mut out);
        assert!(out.is_empty(), "nobody: not on foot");
    }
}
