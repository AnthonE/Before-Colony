//! A pilot's hangar bay: their credits, their stores, the suit standing in the bay (or out on a
//! sortie), and their two stations' queues. Every change a pilot asks for is a method here that
//! either does all of it or refuses with a sentence (nothing half-done), so the server can apply
//! requests as they come and the tests can play whole careers.

use bc_proto::{ChunkDesc, ChunkKind, FrameId, Part, WeaponKind};
use bc_sim::content::salvage::{is_lodestar, part_mass_kg};
use bc_sim::content::{Grade, frame_name};
use bc_sim::sim::{Homecoming, Loadout};
use serde::{Deserialize, Serialize};

use crate::catalogue::{
    MUNITIONS_ITEM, PROPELLANT_ITEM, Station, munitions_per_load, propellant_item, recipe, value, worth,
};
use crate::debrief::{Debrief, Harm, Line, stores_worth};
use crate::exchange::{Exchange, Side};
use crate::fab::{MAX_JOBS, Works};
use crate::faults::{Faults, overhaul_cost};
use crate::item::{Item, Material, Ore, is_line, part_name, thousands};
use crate::stores::{PartUnit, Stores};
use crate::suit::{MODULE_MOUNTS, Slot, Suit, line_of, repair_cost, scrap_yield};
use bc_sim::content::System;
use bc_sim::content::kits::{Kit, RACK};

use crate::wear::{SERVICE_FROM, service_cost};
use crate::weathering::Weathering;
use bc_sim::content::modules::MOUNTS;
use bc_sim::content::systems::{DAMAGED, FAILED, OK};

/// The Charter Board advances a pilot who has lost everything a worn suit at most this often, s
/// ([`Hangar::reissue`]).
pub const REISSUE_EVERY_SECS: u64 = 30 * 60;
/// The first few come with the rifle on them, and a pilot who has yet to down a drone doesn't wait
/// for those: a new pilot who loses a fight goes straight out again. (A few, as a suit left out there
/// is salvage for whoever finds it.)
pub const FIRST_ADVANCES: u8 = 3;

/// A part towed home loose (it was shot off) comes back this worn, %.
pub const SALVAGED_LIMB: u8 = 15;
/// A part still on a hulk towed home, %.
pub const SALVAGED_HULK: u8 = 40;
/// The most batches one job may ask for.
pub const MAX_BATCHES: u32 = 500;

/// What the Charter Board pays, once, on top of the bounty for the first drone a pilot downs, CR. It
/// makes good what the suit came home with, too ([`Debrief::harm`]): a first sortie comes home ahead.
pub const FIRST_DRONE_CR: u64 = 1_000;

/// The rifle an Arrival's Argo came without: in their stores, for them to put on it.
const FIRST_RIFLE: Item = Item::Weapon(WeaponKind::BeamRifle);

/// What the Charter Board hands an Arrival: a worn, second-hand Argo, its beam rifle not on it, and
/// half a tank.
fn worn_argo() -> Suit {
    let mut suit = Suit::complete(FrameId::Argo);
    suit.parts = [Some(70), Some(60), Some(55), Some(65), Some(60), Some(70)];
    suit.mounts[0] = false;
    suit.ammo[0] = 0;
    suit.propellant = suit.tank() / 2;
    // Second-hand, and it shows inside too: its radiators are tired.
    suit.faults.set(System::Radiators, DAMAGED);
    // And outside: a few campaigns' scuffs on its paint, before the pilot adds their own.
    suit.weathering = Weathering { sorties: 6, thrust: 12 * 60 * bc_sim::TICK_HZ, damage: 120, overheats: 0 };
    suit
}

/// Where the pilot's suit is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Bay {
    /// Nothing standing in the bay.
    #[default]
    Empty,
    /// Standing in the gantry.
    Docked { suit: Suit },
    /// Out in the sector, as it launched (flying, or asleep with its pilot away).
    Out { suit: Suit },
}

/// A pilot's hangar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hangar {
    pub credits: u64,
    pub stores: Stores,
    pub bay: Bay,
    pub works: Works,
    /// When the Charter Board last advanced this pilot a suit ([`Hangar::reissue`]), unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reissued_at: Option<u64>,
    /// How many suits it has advanced them, as far as [`FIRST_ADVANCES`].
    #[serde(default, skip_serializing_if = "no_advances")]
    pub advances: u8,
    /// They've downed a drone and been paid for it. Until then the scout off the dock is theirs to
    /// meet as they launch (`bc_sim::sim::scouts`), and a suit advanced comes with a rifle.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blooded: bool,
    /// What the Charter Board paid for the sortie under way (a patrol flown, an ace's bounty), for
    /// its payout sheet: drained into it as the sortie ends, cleared as the next one launches.
    /// Kept, so a sleeper's wake keeps it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sortie_pay: Vec<Line>,
    /// The cosmetics the pilot's wallet held on Elo Pros when the server last read it (as they
    /// signed in), a bit each (`bc_sim::content::cosmetics::Cosmetic::bit`): what they may paint
    /// their suit in (`crate::livery`), and what it shows. The server's word, never the client's.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cosmetics: u32,
    /// The suit as it launched, while the one that came home is worse for it: what the bay's crew would
    /// put it back to ([`Hangar::mend`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim: Option<Suit>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn no_advances(n: &u8) -> bool {
    *n == 0
}

/// The better of a suit and of itself since (of one line): each part as sound as it was in either, with
/// what hangs on it.
fn best_of(mut a: Suit, b: &Suit) -> Suit {
    for part in Part::ALL {
        let k = part as usize;
        if a.parts[k].is_none() {
            a.faults = a.faults.with_part(part, b.faults.of_part(part));
        }
        a.parts[k] = a.parts[k].max(b.parts[k]);
    }
    for sys in System::ALL {
        if b.parts[sys.part() as usize].is_some() {
            a.faults.set(sys, a.faults.level(sys).min(b.faults.level(sys)));
        }
    }
    for m in 0..3 {
        a.mounts[m] |= b.mounts[m];
    }
    for (x, y) in a.modules.iter_mut().zip(b.modules) {
        *x = x.or(y);
    }
    a
}

/// How a request went: what to tell the pilot.
pub type Done = Result<String, String>;

fn refuse<T>(why: impl Into<String>) -> Result<T, String> {
    Err(why.into())
}

/// Server knobs that shape the economy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Jobs run this many times faster than their recipes say (testing, events).
    pub craft_speed: f64,
    /// The foundry's fee, percent of the recipe's, and how many times faster it works (the
    /// colony's great works: `charter::Effects`).
    pub foundry_fee_pct: u64,
    pub foundry_speed: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Self { craft_speed: 1.0, foundry_fee_pct: 100, foundry_speed: 1.0 }
    }
}

impl Rules {
    /// These rules, with what the colony's finished works do.
    pub fn with(self, e: &crate::charter::Effects) -> Self {
        Self { foundry_fee_pct: e.foundry_fee_pct, foundry_speed: e.foundry_speed, ..self }
    }
}

impl Hangar {
    /// What a new pilot starts with: a worn, second-hand Argo, the beam rifle to put on it (their
    /// first drone can't be had without one: `tests/first_drone.rs`), a little propellant and
    /// munitions, and enough credits to get going.
    pub fn starter() -> Self {
        let mut stores = Stores::default();
        stores.add(PROPELLANT_ITEM, 600);
        stores.add(MUNITIONS_ITEM, 100);
        stores.add(Item::Material(Material::Steel), 200);
        stores.add(FIRST_RIFLE, 1);
        Self { credits: 2_000, stores, bay: Bay::Docked { suit: worn_argo() }, ..Self::default() }
    }

    /// Whether the next suit advanced is one of a new pilot's first few ([`Hangar::reissue`]): theirs at
    /// once, whatever else is on its way.
    pub fn newcomer(&self) -> bool {
        !self.blooded && self.advances < FIRST_ADVANCES
    }

    /// A floor under loss: a pilot with no suit in the bay, no torso in the stores to build one on,
    /// and less than a torso's worth in credits, stores and parts (at the colony's values) is
    /// advanced a worn Argo by the Charter Board, as on the day they arrived: at most once every
    /// [`REISSUE_EVERY_SECS`] (`now` is unix seconds). A new pilot, who has yet to down a drone, is
    /// advanced the first few ([`FIRST_ADVANCES`]) whatever they own and without the wait, the rifle
    /// on them. The notice to give them, if it did. Cheap to ask again and again (a session asks once
    /// a second while the bay stands empty): the stores are valued only once the bay is empty and the
    /// half hour is up.
    pub fn reissue(&mut self, now: u64) -> Option<String> {
        let line = FrameId::Argo;
        if !matches!(self.bay, Bay::Empty) {
            return None;
        }
        let first = self.advances < FIRST_ADVANCES;
        if !self.newcomer() {
            if self.stores.parts().iter().any(|p| p.part == Part::Torso) {
                return None;
            }
            if self.reissued_at.is_some_and(|at| now < at + REISSUE_EVERY_SECS) {
                return None;
            }
            let goods: u64 = self.stores.stock().map(|(item, qty)| worth(item, value(item), qty)).sum();
            let parts: u64 = self.stores.parts().iter().map(|p| value(p.item())).sum();
            if self.credits + goods + parts >= value(Item::Part(line, Part::Torso)) {
                return None;
            }
        }
        self.bay = Bay::Docked { suit: worn_argo() };
        let rifle = first || !self.blooded;
        if rifle {
            self.stores.add(FIRST_RIFLE, 1);
            let _ = self.fit(FIRST_RIFLE);
        }
        self.reissued_at = Some(now);
        self.advances = self.advances.saturating_add(1).min(FIRST_ADVANCES);
        let on = if rifle { ", ITS RIFLE ON" } else { "" };
        Some(format!("THE CHARTER BOARD ADVANCES YOU A WORN {}{on}", frame_name(line).to_uppercase()))
    }

    /// The suit standing in the bay.
    pub fn suit(&self) -> Option<&Suit> {
        match &self.bay {
            Bay::Docked { suit } => Some(suit),
            _ => None,
        }
    }

    /// How weathered the suit's paint is (`crate::weathering`), docked or out; 0 with no suit.
    pub fn weathering(&self) -> u8 {
        match &self.bay {
            Bay::Docked { suit } | Bay::Out { suit } => suit.weathering.level(),
            Bay::Empty => 0,
        }
    }

    fn suit_mut(&mut self) -> Result<&mut Suit, String> {
        match &mut self.bay {
            Bay::Docked { suit } => Ok(suit),
            Bay::Out { .. } => refuse("your suit is out in the sector"),
            Bay::Empty => refuse("there's no suit in the bay"),
        }
    }

    /// Runs the stations' clocks to `now`, delivering what they finished; what was delivered.
    pub fn settle(&mut self, now: u64) -> Vec<(Item, u64)> {
        let done = self.works.settle(now);
        for (item, qty) in &done {
            self.stores.add(*item, *qty);
        }
        done
    }

    /// Queues `batches` of the recipe that makes `item`.
    pub fn craft(&mut self, item: Item, batches: u32, now: u64, rules: &Rules) -> Done {
        let Some(r) = recipe(item) else { return refuse(format!("{} can't be made", item.name())) };
        if batches == 0 || batches > MAX_BATCHES {
            return refuse("that's not a number of batches");
        }
        self.settle(now);
        let queue = self.works.queue(r.station);
        if queue.is_full() {
            return refuse(format!(
                "the {} has {MAX_JOBS} jobs queued already",
                r.station.name().to_lowercase()
            ));
        }
        let n = u64::from(batches);
        let fee = r.fee * n * rules.foundry_fee_pct / 100;
        if self.credits < fee {
            return refuse(format!("the foundry wants {fee} cr for that"));
        }
        if !self.stores.has_all(&r.inputs, n) {
            let short: Vec<String> = r
                .inputs
                .iter()
                .filter(|(i, q)| !self.stores.has(*i, q * n))
                .map(|(i, q)| format!("{} {}", i.amount(q * n - self.stores.get(*i)), i.name()))
                .collect();
            return refuse(format!("short of {}", short.join(", ")));
        }
        let _ = self.stores.take_all(&r.inputs, n);
        self.credits -= fee;
        let speed = rules.craft_speed * if r.station == Station::Foundry { rules.foundry_speed } else { 1.0 };
        let secs = (f64::from(r.secs) / speed.max(1e-3)).round().max(1.0) as u32;
        self.works.queue(r.station).push(item, batches, secs, now, rules.foundry_fee_pct);
        Ok(format!("QUEUED {} × {}", batches, item.name().to_uppercase()))
    }

    /// Cancels job `index` at `station`: what its unmade batches would have used comes back.
    pub fn cancel_job(&mut self, station: Station, index: usize, now: u64) -> Done {
        self.settle(now);
        let Some((refund, fee)) = self.works.queue(station).cancel(index, now) else {
            return refuse("no such job");
        };
        self.stores.add_all(&refund, 1);
        self.credits += fee;
        Ok("JOB CANCELLED".into())
    }

    /// Fits `item` from the stores onto the suit in the bay (a torso into an empty bay builds a
    /// new suit on it). A part goes on at the best condition there is.
    pub fn fit(&mut self, item: Item) -> Done {
        match (item, &self.bay) {
            (Item::Part(line, Part::Torso), Bay::Empty) => {
                let Some(unit) = self.stores.take_best_part(line, Part::Torso) else {
                    return refuse(format!("no {} in the stores", item.name()));
                };
                self.bay = Bay::Docked { suit: Suit::on(unit) };
                return Ok(format!("A NEW {} STANDS IN THE BAY", item.name().to_uppercase()));
            }
            (_, Bay::Empty) => return refuse("fit a torso first: it's the cockpit and the reactor"),
            _ => {}
        }
        let (line, slot) = {
            let suit = self.suit_mut()?;
            (suit.line, suit.slot_for(item))
        };
        let Some(slot) = slot else {
            return refuse(match item {
                Item::Part(other, _) if other != line => {
                    format!("{} parts don't fit a {}", frame_name(other), frame_name(line))
                }
                Item::Part(..) | Item::Weapon(_) => format!("there's no free place for a {}", item.name()),
                Item::Module(k) => format!(
                    "there's no free place for a {} (it goes on the {}, one to a suit)",
                    item.name(),
                    part_name(k.part())
                ),
                _ => format!("{} isn't something you fit", item.name()),
            });
        };
        match slot {
            Slot::Part { part } => {
                let Some(unit) = self.stores.take_best_part(line, part) else {
                    return refuse(format!("no {} in the stores", item.name()));
                };
                let suit = self.suit_mut()?;
                suit.parts[part as usize] = Some(unit.condition);
                suit.faults = suit.faults.with_part(part, unit.faults);
                let inside =
                    if unit.faults.is_empty() { String::new() } else { format!(" · {}", unit.faults) };
                Ok(format!(
                    "FITTED {} ({}%){}",
                    item.name().to_uppercase(),
                    unit.condition,
                    inside.to_uppercase()
                ))
            }
            Slot::Module { module } => {
                if !self.stores.take(item, 1) {
                    return refuse(format!("no {} in the stores", item.name()));
                }
                let Item::Module(kind) = item else { return refuse("that isn't equipment") };
                self.suit_mut()?.modules[usize::from(module)] = Some(kind);
                Ok(format!("FITTED {}", item.name().to_uppercase()))
            }
            Slot::Mount { mount } => {
                if !self.stores.take(item, 1) {
                    return refuse(format!("no {} in the stores", item.name()));
                }
                let suit = self.suit_mut()?;
                suit.mounts[usize::from(mount)] = true;
                suit.ammo[usize::from(mount)] = 0;
                Ok(format!("FITTED {}", item.name().to_uppercase()))
            }
        }
    }

    /// Takes what's in `slot` off the suit into the stores. The torso can't come off while
    /// anything else is on it; taking it off leaves the bay empty. A tank that comes off (an
    /// auxiliary or extended tank, or the part it's on) leaves what no longer fits pumped back to
    /// the stores.
    pub fn strip(&mut self, slot: Slot) -> Done {
        let before = self.suit().cloned();
        let done = self.strip_off(slot)?;
        // (What the pilot takes off themselves, the crew don't put back.)
        if let (Some(trim), Some(before)) = (&mut self.trim, before) {
            let Bay::Docked { suit: now } = &self.bay else {
                self.trim = None;
                return Ok(done);
            };
            for p in 0..Part::COUNT {
                if before.parts[p].is_some() && now.parts[p].is_none() {
                    trim.parts[p] = None;
                }
            }
            for m in 0..3 {
                trim.mounts[m] &= now.mounts[m] || !before.mounts[m];
            }
            for k in 0..MODULE_MOUNTS {
                if before.modules[k].is_some() && now.modules[k].is_none() {
                    trim.modules[k] = None;
                }
            }
        }
        Ok(match self.settle_tank() {
            0 => done,
            kg => format!("{done} · {kg} KG PROPELLANT BACK TO THE STORES"),
        })
    }

    /// Pumps what the suit's tank no longer holds back to the stores; how much, kg.
    fn settle_tank(&mut self) -> u32 {
        let Bay::Docked { suit } = &mut self.bay else { return 0 };
        let over = suit.propellant.saturating_sub(suit.tank());
        suit.propellant -= over;
        self.stores.add(propellant_item(suit.grade), u64::from(over));
        over
    }

    fn strip_off(&mut self, slot: Slot) -> Done {
        let suit = self.suit_mut()?;
        let line = suit.line;
        match slot {
            Slot::Part { part: Part::Torso } => {
                if suit.fitted().count() > 1 || suit.mounts.iter().any(|m| *m) {
                    return refuse("strip everything else first");
                }
                if suit.modules.iter().any(|m| m.is_some()) {
                    return refuse("strip everything else first");
                }
                let condition = suit.parts[Part::Torso as usize].unwrap_or(1);
                let (propellant, grade) = (suit.propellant, suit.grade);
                let faults = suit.faults.of_part(Part::Torso);
                self.stores.add_part(PartUnit { line, part: Part::Torso, condition, faults });
                self.stores.add(propellant_item(grade), u64::from(propellant));
                self.bay = Bay::Empty;
                Ok("THE BAY IS EMPTY".into())
            }
            Slot::Part { part } => {
                let Some(condition) = suit.parts[part as usize].take() else {
                    return refuse(format!("there's no {} fitted", part_name(part)));
                };
                let faults = suit.faults.of_part(part);
                suit.faults = suit.faults.with_part(part, Faults::NONE);
                // The next one fitted starts its systems' service lives afresh.
                for sys in System::ALL.into_iter().filter(|s| s.part() == part) {
                    suit.wear.reset(sys, line);
                }
                // Its equipment comes off with it, into the stores.
                let mut gear = Vec::new();
                for (k, m) in suit.modules.iter_mut().enumerate() {
                    if MOUNTS[k] == part
                        && let Some(kind) = m.take()
                    {
                        gear.push(kind);
                    }
                }
                // Its weapons come off with it.
                let mut notes = vec![format!("{} OFF", part_name(part).to_uppercase())];
                let mut off = Vec::new();
                for m in 0..3 {
                    if suit.mounts[m] && !suit.mount_has_its_part(m) {
                        off.push(m);
                    }
                }
                for m in off {
                    notes.push(self.unmount(m));
                }
                for kind in gear {
                    self.stores.add(Item::Module(kind), 1);
                    notes.push(format!("{} OFF", kind.name().to_uppercase()));
                }
                self.stores.add_part(PartUnit { line, part, condition, faults });
                Ok(notes.join(" · "))
            }
            Slot::Module { module } => {
                let m = usize::from(module);
                let Some(kind) = suit.modules.get_mut(m).and_then(|k| k.take()) else {
                    return refuse("there's no equipment on that mount");
                };
                self.stores.add(Item::Module(kind), 1);
                Ok(format!("{} OFF", kind.name().to_uppercase()))
            }
            Slot::Mount { mount } => {
                let m = usize::from(mount);
                if m >= 3 || !suit.mounts[m] {
                    return refuse("there's no weapon on that mount");
                }
                Ok(self.unmount(m))
            }
        }
    }

    /// Takes the weapon off mount `m` (fitted), unloading its rounds.
    fn unmount(&mut self, m: usize) -> String {
        let Bay::Docked { suit } = &mut self.bay else { return String::new() };
        let Some(w) = suit.weapon_on(m) else { return String::new() };
        suit.mounts[m] = false;
        let rounds = std::mem::take(&mut suit.ammo[m]);
        let full = suit.full_load(m);
        if full > 0 {
            self.stores.add(MUNITIONS_ITEM, u64::from(rounds) * munitions_per_load(w) / u64::from(full));
        }
        self.stores.add(Item::Weapon(w), 1);
        format!("{} OFF", Item::Weapon(w).name().to_uppercase())
    }

    /// Strips the suit bare, torso and all: everything to the stores.
    pub fn dismantle(&mut self) -> Done {
        self.suit_mut()?;
        for m in 0..3 {
            let _ = self.strip(Slot::Mount { mount: m });
        }
        for m in 0..MODULE_MOUNTS as u8 {
            let _ = self.strip(Slot::Module { module: m });
        }
        for part in Part::ALL {
            if part != Part::Torso {
                let _ = self.strip(Slot::Part { part });
            }
        }
        self.strip(Slot::Part { part: Part::Torso })
    }

    /// What the bay's crew ask to put the suit in the bay back as it launched, CR: what was done to it
    /// ([`Harm`]), as its sortie's sheet said. 0 with nothing to mend.
    pub fn mend_cr(&self) -> u64 {
        match (&self.bay, &self.trim) {
            (Bay::Docked { suit }, Some(trim)) if trim.line == suit.line => Harm::between(trim, suit).total(),
            _ => 0,
        }
    }

    /// Has the bay's crew put the suit back as it launched, for credits and nothing from the stores: its
    /// armour, the systems that are worse, and what was shot off it. (A pilot with the materials repairs
    /// it for less: [`Hangar::repair`].)
    pub fn mend(&mut self) -> Done {
        let ask = self.mend_cr();
        if ask == 0 {
            self.suit_mut()?;
            return refuse("there's nothing to mend: it stands as it launched");
        }
        if self.credits < ask {
            return refuse(format!(
                "mending it is {} CR and you have {}: repair what you can from the stores",
                thousands(ask),
                thousands(self.credits)
            ));
        }
        let Some(trim) = self.trim.take() else { return refuse("there's nothing to mend") };
        let suit = self.suit_mut()?;
        for part in Part::ALL {
            let k = part as usize;
            let Some(was) = trim.parts[k] else { continue };
            if suit.parts[k].is_none() {
                suit.faults = suit.faults.with_part(part, trim.faults.of_part(part));
                for sys in System::ALL.into_iter().filter(|s| s.part() == part) {
                    suit.wear.reset(sys, suit.line);
                }
            }
            suit.parts[k] = suit.parts[k].max(Some(was));
        }
        for sys in System::ALL {
            if suit.faults.level(sys) > trim.faults.level(sys) && suit.parts[sys.part() as usize].is_some() {
                suit.faults.set(sys, OK);
                suit.wear.reset(sys, suit.line);
            }
        }
        for m in 0..3 {
            if trim.mounts[m] && !suit.mounts[m] {
                (suit.mounts[m], suit.ammo[m]) = (true, 0);
            }
        }
        for (now, was) in suit.modules.iter_mut().zip(trim.modules) {
            *now = now.or(was);
        }
        self.credits -= ask;
        Ok(format!("MENDED: AS IT LAUNCHED · {} CR", thousands(ask)))
    }

    /// Repairs `part` on the suit in the bay (or every part) as far as the stores allow.
    pub fn repair(&mut self, part: Option<Part>) -> Done {
        let suit = self.suit_mut()?.clone();
        let parts: Vec<Part> = match part {
            Some(p) => vec![p],
            None => suit.fitted().map(|(p, _)| p).collect(),
        };
        let mut fixed = Vec::new();
        let mut short = false;
        for p in parts {
            let Some(from) = suit.parts[p as usize] else { continue };
            // The furthest it can go with what's in the stores.
            let mut to = 100;
            while to > from && !self.stores.has_all(&repair_cost(suit.line, p, from, to), 1) {
                to -= 1;
            }
            if to < 100 {
                short = true;
            }
            if to > from {
                let _ = self.stores.take_all(&repair_cost(suit.line, p, from, to), 1);
                self.suit_mut()?.parts[p as usize] = Some(to);
                fixed.push(format!("{} {from}→{to}%", part_name(p).to_uppercase()));
            }
        }
        match (fixed.is_empty(), short) {
            (true, true) => refuse("not enough in the stores to repair that"),
            (true, false) => refuse("nothing needs repairing"),
            (false, _) => Ok(format!("REPAIRED {}", fixed.join(" · "))),
        }
    }

    /// Restores the damaged and failed systems inside `part` (or every part) as far as the stores
    /// allow, one system at a time.
    pub fn overhaul(&mut self, part: Option<Part>) -> Done {
        let suit = self.suit_mut()?.clone();
        let mut fixed = Vec::new();
        let mut short = false;
        for (sys, level) in suit.faults.iter() {
            if part.is_some_and(|p| p != sys.part()) || suit.parts[sys.part() as usize].is_none() {
                continue;
            }
            if !self.stores.take_all(&overhaul_cost(suit.line, level), 1) {
                short = true;
                continue;
            }
            let s = self.suit_mut()?;
            s.faults.set(sys, OK);
            s.wear.reset(sys, suit.line);
            fixed.push(sys.name().to_uppercase());
        }
        // Then a service for what's working but worn: its life starts again, for less than an
        // overhaul would take once it's worn out.
        for (sys, f) in suit.wear.systems(suit.line) {
            let fitted = suit.parts[sys.part() as usize].is_some();
            if f < SERVICE_FROM
                || !fitted
                || part.is_some_and(|p| p != sys.part())
                || suit.faults.level(sys) != OK
            {
                continue;
            }
            if !self.stores.take_all(&service_cost(suit.line), 1) {
                short = true;
                continue;
            }
            self.suit_mut()?.wear.reset(sys, suit.line);
            fixed.push(format!("{} (SERVICED)", sys.name().to_uppercase()));
        }
        match (fixed.is_empty(), short) {
            (true, true) => {
                refuse("not enough in the stores to overhaul that (machined components, electronics)")
            }
            (true, false) => refuse("nothing inside needs overhauling"),
            (false, _) => Ok(format!("OVERHAULED {}", fixed.join(" · "))),
        }
    }

    /// Melts down one `item` from the stores (a part: the worst there is) for half its materials.
    pub fn scrap(&mut self, item: Item) -> Done {
        let condition = match item {
            Item::Part(line, part) => match self.stores.take_worst_part(line, part) {
                Some(u) => u.condition,
                None => return refuse(format!("no {} in the stores", item.name())),
            },
            Item::Weapon(_) | Item::Module(_) if self.stores.take(item, 1) => 100,
            _ => return refuse(format!("{} can't be scrapped", item.name())),
        };
        let back = scrap_yield(item, condition);
        self.stores.add_all(&back, 1);
        let what: Vec<String> = back.iter().map(|(i, q)| format!("{} {}", i.amount(*q), i.name())).collect();
        Ok(format!("SCRAPPED {}: {}", item.name().to_uppercase(), what.join(", ")))
    }

    /// Fuels the suit in the bay with propellant of `grade`: what's in its tank of another grade
    /// is pumped back to the stores as what it is, and the tank is filled from the stores as far as
    /// they go (a launch tops it up from the same grade).
    pub fn fuel(&mut self, grade: Grade) -> Done {
        let Bay::Docked { suit } = &mut self.bay else {
            return refuse("there's no suit in the bay to fuel");
        };
        let mut pumped = 0;
        if suit.grade != grade {
            pumped = suit.propellant;
            self.stores.add(propellant_item(suit.grade), u64::from(pumped));
            (suit.propellant, suit.grade) = (0, grade);
        }
        let want = u64::from(suit.tank().saturating_sub(suit.propellant));
        let got = self.stores.take_up_to(propellant_item(grade), want) as u32;
        suit.propellant += got;
        let name = grade.name().to_uppercase();
        let (now, tank) = (suit.propellant, suit.tank());
        let back = match pumped {
            0 => String::new(),
            kg => format!(" · {kg} KG PUMPED BACK TO THE STORES"),
        };
        Ok(format!("TANK {now} / {tank} KG {name}{back}"))
    }

    /// Readies the suit in the bay for launch: tops up its tank and reloads its guns from the
    /// stores, and sends it out. What the simulation launches.
    pub fn launch(&mut self) -> Result<Loadout, String> {
        let suit = match &self.bay {
            Bay::Docked { suit } => suit.clone(),
            Bay::Out { .. } => return refuse("your suit is already out"),
            Bay::Empty => return refuse("there's no suit in the bay: build one"),
        };
        let mut suit = suit;
        let want = u64::from(suit.tank().saturating_sub(suit.propellant));
        suit.propellant += self.stores.take_up_to(propellant_item(suit.grade), want) as u32;
        if suit.propellant == 0 {
            return refuse(match suit.grade {
                Grade::Standard => "the tank is dry and there's no propellant in the stores".into(),
                g => format!(
                    "the tank is dry and there's no {} propellant in the stores",
                    g.name().to_lowercase()
                ),
            });
        }
        for m in 0..3 {
            let Some(w) = suit.weapon_on(m) else { continue };
            let full = suit.full_load(m);
            if !suit.mounts[m] || full == 0 {
                continue;
            }
            let per_load = munitions_per_load(w);
            let need = u64::from(full - suit.ammo[m].min(full));
            let kg = (need * per_load).div_ceil(u64::from(full));
            let have = self.stores.get(MUNITIONS_ITEM);
            let (kg, rounds) =
                if have >= kg { (kg, need) } else { (have, have * u64::from(full) / per_load) };
            let _ = self.stores.take(MUNITIONS_ITEM, kg);
            suit.ammo[m] = (u64::from(suit.ammo[m]) + rounds).min(u64::from(full)) as u16;
        }
        // The rack: up to three of each consumable in the stores.
        for kit in Kit::ALL {
            suit.kits[kit as usize] = self.stores.take_up_to(Item::Kit(kit), u64::from(RACK)) as u8;
        }
        let loadout = suit.loadout();
        self.bay = Bay::Out { suit };
        // A new sortie's sheet: what the Board paid late for the last one stays off it.
        self.sortie_pay.clear();
        Ok(loadout)
    }

    /// The Charter Board paid `cr` for the sortie, as `what` (`PATROL #3`, `ACE LYRA`): a line on
    /// its payout sheet.
    pub fn board_paid(&mut self, what: String, cr: u64) {
        if cr > 0 {
            self.sortie_pay.push(Line { what, cr: i64::try_from(cr).unwrap_or(i64::MAX) });
        }
    }

    /// A sortie that earned `bounty`: the pilot's first is paid [`FIRST_DRONE_CR`] more, once, and
    /// `harm` CR, what was done to the suit they brought home.
    fn first_drone(&mut self, bounty: u32, harm: u64) {
        if bounty > 0 && !self.blooded {
            self.blooded = true;
            self.credits += FIRST_DRONE_CR + harm;
            self.board_paid("YOUR FIRST DRONE".into(), FIRST_DRONE_CR);
            self.board_paid("THE BOARD MAKES IT GOOD, ONCE".into(), harm);
        }
    }

    /// The Board's pay for the sortie, onto its sheet.
    fn drain_sortie_pay(&mut self, debrief: &mut Debrief) {
        for l in std::mem::take(&mut self.sortie_pay) {
            debrief.paid(&l.what, l.cr.unsigned_abs());
        }
    }

    /// The suit came home: what's left of it stands in the bay again, its hold and whatever it
    /// towed in go to the stores, and its bounties are paid. What to tell the pilot.
    pub fn came_home(&mut self, home: &Homecoming) -> String {
        self.came_home_debriefed(home).0
    }

    /// [`Hangar::came_home`], and the sortie's payout sheet (`debrief`), with what the Charter
    /// Board paid for it ([`Hangar::board_paid`]).
    pub fn came_home_debriefed(&mut self, home: &Homecoming) -> (String, Debrief) {
        let mut suit = match std::mem::take(&mut self.bay) {
            Bay::Out { suit } | Bay::Docked { suit } => suit,
            Bay::Empty => Suit::complete(line_of(home.frame)),
        };
        let out = suit.clone();
        let before = suit.parts;
        suit.came_home(home);
        // The paint remembers the sortie (`weathering`).
        suit.weathering.sortie(&home.usage, &before, &suit.parts);
        // Wear from use: what's had its service life comes home a level worse.
        suit.wear.add(&home.usage);
        let (line, parts) = (suit.line, suit.parts);
        let worn = suit.wear.wear_out(&mut suit.faults, line, |p| parts[p as usize].is_some());
        // What's left in the rack goes back on the shelf.
        for kit in Kit::ALL {
            self.stores.add(Item::Kit(kit), u64::from(home.kits.get(kit)));
        }
        suit.kits = [0; Kit::COUNT];
        self.bay = Bay::Docked { suit };
        let mut notes = vec!["DOCKED".to_string()];
        let mut ore_worth = 0;
        for (kind, kg) in home.cargo_kg.iter().enumerate() {
            if let (Some(ore), true) = (Ore::from_cargo(kind), *kg > 0) {
                let item = Item::Ore(ore);
                self.stores.add(item, u64::from(*kg));
                ore_worth += worth(item, value(item), u64::from(*kg));
                notes.push(format!("{} {}", item.amount(u64::from(*kg)), ore.name()));
            }
        }
        let mut salvage_worth = 0;
        if let Some(desc) = home.held {
            let had = stores_worth(&self.stores);
            notes.extend(self.salvage(&desc));
            salvage_worth = stores_worth(&self.stores).saturating_sub(had);
        }
        if home.bounty > 0 {
            self.credits += u64::from(home.bounty);
            notes.push(format!("BOUNTY {} CR", home.bounty));
        }
        for sys in worn {
            notes.push(format!("{} WORN: OVERHAUL IT", sys.name().to_uppercase()));
        }
        let mut kits_back = [0u8; Kit::COUNT];
        for kit in Kit::ALL {
            kits_back[kit as usize] = home.kits.get(kit);
        }
        let back = match &self.bay {
            Bay::Docked { suit } => suit,
            _ => &out,
        };
        let mut debrief = Debrief::docked(&out, back, &kits_back, home.bounty, ore_worth, salvage_worth);
        // What the crew would put it back to: as it launched, or as it did before that, if it went out
        // unmended.
        let trim = match self.trim.take() {
            Some(t) if t.line == out.line => best_of(t, &out),
            _ => out.clone(),
        };
        let harmed = Harm::between(&trim, back).total() > 0;
        self.trim = harmed.then_some(trim);
        self.first_drone(home.bounty, debrief.harm());
        self.drain_sortie_pay(&mut debrief);
        (notes.join(" · "), debrief)
    }

    /// The suit was destroyed: the bay stays empty; the bounties it earned are still paid.
    pub fn lost(&mut self, bounty: u32) -> String {
        self.lost_debriefed(bounty).0
    }

    /// [`Hangar::lost`], and the sortie's payout sheet (`debrief`): the suit as it went out is
    /// gone, and what the Charter Board paid for the sortie is on it.
    pub fn lost_debriefed(&mut self, bounty: u32) -> (String, Debrief) {
        let out = match std::mem::take(&mut self.bay) {
            Bay::Out { suit } => Some(suit),
            _ => None,
        };
        self.trim = None;
        // (A new pilot's is the Board's own, and it stands them another: what it was worth isn't theirs
        // to lose, and reads like a debt.)
        let theirs = !self.newcomer();
        let mut debrief = Debrief::lost(out.as_ref().filter(|_| theirs), bounty);
        self.first_drone(bounty, 0);
        self.drain_sortie_pay(&mut debrief);
        self.credits += u64::from(bounty);
        let text = if bounty > 0 { format!("SUIT LOST · BOUNTY {bounty} CR") } else { "SUIT LOST".into() };
        (text, debrief)
    }

    /// The colony's tugs went out for the wreck of the suit its pilot ejected from
    /// (`docs/DESIGN.md`, "Doom and ejecting"): what they brought home goes to the stores, as
    /// salvage does, but for a torso that wasn't doomed (`torso`), which comes home as a part
    /// rather than scrap. `None`: there was nothing left to bring. Its notes.
    pub fn towed(&mut self, wreck: Option<&ChunkDesc>, torso: bool) -> Vec<String> {
        let Some(desc) = wreck else {
            return vec!["THE TUGS FOUND NOTHING OF YOUR WRECK TO BRING HOME".into()];
        };
        let mut notes = vec!["THE TUGS BROUGHT YOUR WRECK HOME".to_string()];
        match desc.kind {
            ChunkKind::Hulk { frame, parts, faction } if torso && parts & (1 << Part::Torso as u8) != 0 => {
                let line = line_of(frame);
                if is_line(line) {
                    let faults = Faults::all(Part::Torso, DAMAGED);
                    self.stores.add_part(PartUnit {
                        line,
                        part: Part::Torso,
                        condition: SALVAGED_HULK,
                        faults,
                    });
                    notes.push(format!(
                        "SALVAGED {} ({SALVAGED_HULK}%)",
                        Item::Part(line, Part::Torso).name().to_uppercase()
                    ));
                }
                let rest = ChunkDesc {
                    kind: ChunkKind::Hulk { frame, faction, parts: parts & !(1 << Part::Torso as u8) },
                    ..*desc
                };
                notes.extend(self.salvage(&rest));
            }
            _ => notes.extend(self.salvage(desc)),
        }
        notes
    }

    /// The tugs went out for the wreck of one of the Almagest's aces, `name`, which the pilot downed and
    /// took the bounty on as the rights to (`docs/DESIGN.md`, "Aces"): what they brought home goes
    /// to the stores, as salvage does. `None`: someone else got to it first, or it's gone. Its
    /// notes.
    pub fn towed_ace(&mut self, wreck: Option<&ChunkDesc>, name: &str) -> Vec<String> {
        let Some(desc) = wreck else {
            return vec![format!("THE TUGS FOUND NOTHING OF {name}'S WRECK TO BRING HOME")];
        };
        let mut notes = vec![format!("THE TUGS BROUGHT {name}'S WRECK HOME")];
        notes.extend(self.salvage(desc));
        notes
    }

    /// The suit was out when the sector lost track of it (a server restart, cleared for room):
    /// the colony's tugs bring it in as it launched.
    pub fn recover(&mut self) -> bool {
        match std::mem::take(&mut self.bay) {
            Bay::Out { mut suit } => {
                for kit in Kit::ALL {
                    self.stores.add(Item::Kit(kit), u64::from(suit.kits[kit as usize]));
                }
                suit.kits = [0; Kit::COUNT];
                self.bay = Bay::Docked { suit };
                true
            }
            other => {
                self.bay = other;
                false
            }
        }
    }

    /// What something towed home becomes: ore, a worn part (of a line pilots build), or scrap
    /// (the simulation's own cargo kinds for what a part is made of).
    fn salvage(&mut self, desc: &ChunkDesc) -> Vec<String> {
        let mut notes = Vec::new();
        match desc.kind {
            ChunkKind::Ore { ore } => {
                if let Some(o) = Ore::from_cargo(usize::from(ore)) {
                    self.stores.add(Item::Ore(o), u64::from(desc.mass_kg));
                    notes.push(format!("{} {}", Item::Ore(o).amount(u64::from(desc.mass_kg)), o.name()));
                }
            }
            ChunkKind::Limb { frame, part, .. } => {
                let line = line_of(frame);
                if is_line(line) {
                    // It was shot off: everything inside it failed.
                    let faults = Faults::all(part, FAILED);
                    self.stores.add_part(PartUnit { line, part, condition: SALVAGED_LIMB, faults });
                    notes.push(format!(
                        "SALVAGED {} ({SALVAGED_LIMB}%)",
                        Item::Part(line, part).name().to_uppercase()
                    ));
                } else {
                    notes.push(self.scrap_metal(line, desc.mass_kg));
                }
            }
            ChunkKind::Hulk { frame, parts, .. } => {
                let line = line_of(frame);
                for part in Part::ALL {
                    if parts & (1 << part as u8) == 0 {
                        continue;
                    }
                    if is_line(line) && part != Part::Torso {
                        let faults = Faults::all(part, DAMAGED);
                        self.stores.add_part(PartUnit { line, part, condition: SALVAGED_HULK, faults });
                        notes.push(format!(
                            "SALVAGED {} ({SALVAGED_HULK}%)",
                            Item::Part(line, part).name().to_uppercase()
                        ));
                    } else {
                        // A torso that died is only good for scrap, as is a drone.
                        notes.push(self.scrap_metal(line, part_mass_kg(frame, part)));
                    }
                }
            }
        }
        notes
    }

    /// Scrap from a suit of `line`, as the simulation's cargo counts it: a Lodestar's siderium goes
    /// with the exotics, everyone else's metal with the titanium.
    fn scrap_metal(&mut self, line: FrameId, kg: u32) -> String {
        let ore = if is_lodestar(line) { Ore::Exotics } else { Ore::Titanium };
        self.stores.add(Item::Ore(ore), u64::from(kg));
        format!("{} {} (SCRAP)", Item::Ore(ore).amount(u64::from(kg)), ore.name())
    }

    /// Collects what the exchange owes this pilot. Its notes.
    pub fn collect(&mut self, exchange: &mut Exchange, trader: &str) -> Vec<String> {
        let a = exchange.collect(trader);
        self.credits += a.credits;
        for (item, qty) in a.goods {
            self.stores.add(item, qty);
        }
        a.notes
    }

    /// Places an order on the exchange, handing over its escrow from this hangar, and collects
    /// whatever filled at once.
    #[allow(clippy::too_many_arguments)]
    pub fn trade(
        &mut self,
        exchange: &mut Exchange,
        trader: &str,
        item: Item,
        side: Side,
        price: u64,
        qty: u64,
        rest: bool,
    ) -> Done {
        if !item.valid() {
            return refuse("no such item");
        }
        let escrow = match side {
            Side::Sell => {
                if !self.stores.take(item, qty) {
                    return refuse(match item {
                        Item::Part(..) => {
                            format!("you have {} new {} to sell", self.stores.get(item), item.name())
                        }
                        _ => {
                            format!("you have {} {} to sell", item.amount(self.stores.get(item)), item.name())
                        }
                    });
                }
                0
            }
            Side::Buy => {
                let e = Exchange::escrow_for(item, price, qty);
                if self.credits < e {
                    return refuse(format!("that needs {e} cr, and you have {}", self.credits));
                }
                self.credits -= e;
                e
            }
        };
        match exchange.place(trader, item, side, price, qty, escrow, rest) {
            Ok(placed) => {
                let mut notes = self.collect(exchange, trader);
                if let Some(id) = placed.resting {
                    let left = exchange.orders(trader).find(|o| o.id == id).map_or(0, |o| o.qty);
                    notes.push(format!("ORDER #{id} WAITING: {} {}", item.amount(left), item.name()));
                } else if placed.fills.is_empty() {
                    notes.push("NOTHING MATCHED".into());
                }
                Ok(notes.join(" · "))
            }
            Err(e) => {
                // Hand the escrow straight back.
                match side {
                    Side::Sell => self.stores.add(item, qty),
                    Side::Buy => self.credits += escrow,
                }
                refuse(e.text())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bc_proto::Faction;

    fn home_as(suit: &Suit) -> Homecoming {
        let l = suit.loadout();
        Homecoming {
            frame: suit.line,
            parts: l.parts,
            mounts: l.mounts,
            ammo: l.ammo,
            propellant: l.propellant,
            grade: l.grade,
            systems: l.systems,
            modules: l.modules,
            kits: l.kits,
            usage: Default::default(),
            cargo_kg: [0; 4],
            held: None,
            bounty: 0,
        }
    }

    #[test]
    fn a_new_pilot_can_launch_straight_away() {
        let mut h = Hangar::starter();
        let l = h.launch().unwrap();
        assert!(l.parts.iter().all(|p| *p > 0.0 && *p < 1.0), "worn but whole");
        assert_eq!(l.mounts, 0b110, "no beam rifle");
        assert_eq!(l.propellant, 2_100.0, "the stores topped the tank up as far as they could");
        assert_eq!(l.ammo[1], 400);
        assert!(matches!(h.bay, Bay::Out { .. }));
        assert!(h.launch().is_err());
    }

    /// The bay's tank is the simulation's: an Argo's holds 3 t, 4.2 t with an auxiliary tank on the
    /// backpack, 3.75 t with an extended tank in the torso, 5.25 t with both.
    #[test]
    fn the_tanks_hold_what_the_suit_flies_with() {
        use bc_sim::content::ModuleKind::{AuxiliaryTank, ExtendedTank};
        for (fitted, kg) in [
            (vec![], 3_000),
            (vec![(4, AuxiliaryTank)], 4_200),
            (vec![(1, ExtendedTank)], 3_750),
            (vec![(1, ExtendedTank), (4, AuxiliaryTank)], 5_250),
        ] {
            let mut s = Suit::complete(FrameId::Argo);
            for (m, k) in fitted {
                s.modules[m] = Some(k);
            }
            assert_eq!(s.tank(), kg);
            assert_eq!(s.stats().tank_kg, kg);
        }
    }

    /// Taking a tank off pumps back to the stores what no longer fits.
    #[test]
    fn stripping_a_tank_pumps_back_what_no_longer_fits() {
        let mut h = Hangar::starter();
        let Bay::Docked { suit } = &mut h.bay else { panic!("a suit in the bay") };
        suit.modules[4] = Some(bc_sim::content::ModuleKind::AuxiliaryTank);
        suit.propellant = suit.tank();
        assert_eq!(suit.propellant, 4_200);
        let before = h.stores.get(PROPELLANT_ITEM);
        let done = h.strip(Slot::Module { module: 4 }).unwrap();
        assert!(done.contains("1200 KG PROPELLANT BACK"), "{done}");
        assert_eq!(h.suit().unwrap().propellant, 3_000);
        assert_eq!(h.stores.get(PROPELLANT_ITEM), before + 1_200);
        // Nothing to pump back: nothing said.
        assert!(!h.strip(Slot::Mount { mount: 1 }).unwrap().contains("PROPELLANT"));
    }

    /// Fuelling with another grade pumps what's in the tank back to the stores as what it is and
    /// fills it from the new grade; a launch tops it up from the same grade, and it comes home.
    #[test]
    fn fuelling_with_a_purer_grade() {
        let mut h = Hangar::starter();
        let refined = propellant_item(Grade::Refined);
        h.stores.add(refined, 1_000);
        let (before, had) = (h.stores.get(PROPELLANT_ITEM), h.suit().unwrap().propellant);
        let done = h.fuel(Grade::Refined).unwrap();
        assert!(done.contains("REFINED") && done.contains("PUMPED BACK"), "{done}");
        assert_eq!(h.stores.get(PROPELLANT_ITEM), before + u64::from(had));
        assert_eq!((h.suit().unwrap().grade, h.suit().unwrap().propellant), (Grade::Refined, 1_000));
        assert_eq!(h.stores.get(refined), 0);
        // Its own grade again: nothing pumped back, topped up as far as the stores go.
        h.stores.add(refined, 200);
        assert!(!h.fuel(Grade::Refined).unwrap().contains("PUMPED"));
        assert_eq!(h.suit().unwrap().propellant, 1_200);
        // A launch tops up from the same grade, and none of the standard in the stores.
        h.stores.add(refined, 300);
        let standard = h.stores.get(PROPELLANT_ITEM);
        let l = h.launch().unwrap();
        assert_eq!((l.grade, l.propellant), (Grade::Refined, 1_500.0));
        assert_eq!(h.stores.get(PROPELLANT_ITEM), standard);
        let Bay::Out { suit } = h.bay.clone() else { panic!() };
        let mut home = home_as(&suit);
        home.propellant = 600.0;
        h.came_home(&home);
        assert_eq!((h.suit().unwrap().grade, h.suit().unwrap().propellant), (Grade::Refined, 600));
        // Dry, with none of its grade in the stores, it says which it's out of.
        h.suit_mut().unwrap().propellant = 0;
        assert!(h.launch().unwrap_err().contains("refined"));
    }

    /// Lost and broke, a pilot is advanced a worn Argo, but not twice in half an hour, not while a
    /// suit stands in the bay or a torso waits in the stores, and not while they're worth a torso.
    #[test]
    fn the_charter_board_advances_a_worn_argo_to_a_pilot_who_lost_everything() {
        let t0 = 1_800_000_000;
        let mut h = Hangar { blooded: true, advances: FIRST_ADVANCES, ..Hangar::starter() };
        assert_eq!(h.reissue(t0), None, "a suit stands in the bay");
        let _ = h.launch().unwrap();
        assert_eq!(h.reissue(t0), None, "it's out there");
        h.lost(0);
        // An Arrival's 2,000 cr and stores are less than a torso: lose the first suit, and that's
        // everything. Worth a torso, there's no advance.
        let torso = value(Item::Part(FrameId::Argo, Part::Torso));
        assert!(h.credits < torso, "a torso is {torso} cr");
        h.credits = torso;
        assert_eq!(h.reissue(t0), None, "worth a torso");
        h.credits = torso / 4;
        let note = h.reissue(t0).expect("reissued");
        assert!(note.contains("ADVANCES YOU A WORN"), "{note}");
        assert_eq!(h.suit(), Hangar::starter().suit(), "the suit an Arrival gets");
        assert_eq!((h.reissued_at, h.advances), (Some(t0), FIRST_ADVANCES));
        // Lost again within the half hour: nothing; after it, another.
        let _ = h.launch();
        h.lost(0);
        assert_eq!(h.reissue(t0 + REISSUE_EVERY_SECS - 1), None, "not twice in half an hour");
        assert!(h.reissue(t0 + REISSUE_EVERY_SECS).is_some());
        // A torso in the stores is a suit to build: no advance.
        h.lost(0);
        h.reissued_at = None;
        h.stores.add_part(PartUnit { condition: 5, ..PartUnit::new(FrameId::Argo, Part::Torso) });
        assert_eq!(h.reissue(t0), None, "a torso to build on");
        // It's kept with the hangar, and an old record without it reads as never.
        let saved = serde_json::to_string(&Hangar { reissued_at: Some(t0), ..Hangar::default() }).unwrap();
        assert_eq!(serde_json::from_str::<Hangar>(&saved).unwrap().reissued_at, Some(t0));
        let old = serde_json::to_string(&Hangar::default()).unwrap();
        assert!(!old.contains("reissued_at"));
        assert_eq!(serde_json::from_str::<Hangar>(&old).unwrap().reissued_at, None);
    }

    /// A new pilot who loses their first fights goes straight out again: another Argo each time, its
    /// rifle on it, whatever the tugs brought home of the last; and no sheet to say what it was worth.
    /// After a few they wait the half hour, like anyone.
    #[test]
    fn a_new_pilot_who_loses_goes_straight_out_again() {
        let t0 = 1_800_000_000;
        let mut h = Hangar::starter();
        for n in 1..=FIRST_ADVANCES {
            let _ = h.launch().unwrap();
            assert_eq!(h.lost_debriefed(0), ("SUIT LOST".into(), Debrief::default()), "loss {n}");
            h.stores.add_part(PartUnit { condition: 30, ..PartUnit::new(FrameId::Argo, Part::Torso) });
            let note = h.reissue(t0 + u64::from(n)).expect("another, at once");
            assert!(note.ends_with("A WORN ARGO, ITS RIFLE ON"), "{note}");
            let suit = h.suit().expect("a suit");
            assert!((0..3).all(|m| suit.weapon_on(m).is_none() || suit.mounts[m]), "armed");
        }
        let _ = h.launch().unwrap();
        let (_, sheet) = h.lost_debriefed(0);
        assert!(sheet.lines.iter().any(|l| l.what == "THE SUIT"), "{sheet:?}");
        assert_eq!(h.reissue(t0 + 60), None);
        let _ = std::mem::take(&mut h.stores);
        assert!(h.reissue(t0 + 60 + REISSUE_EVERY_SECS).is_some());
    }

    /// Asked once a second while the bay stands empty (as a session asks), the advance comes the
    /// moment the half hour is up, and asking before then changes nothing.
    #[test]
    fn asked_every_second_the_advance_comes_when_the_half_hour_is_up() {
        let t0 = 1_800_000_000;
        let vet = Hangar { blooded: true, advances: FIRST_ADVANCES, ..Hangar::default() };
        let mut h = Hangar { reissued_at: Some(t0), ..vet };
        let due = t0 + REISSUE_EVERY_SECS;
        for now in t0..due {
            assert_eq!(h.reissue(now), None, "{} s early", due - now);
        }
        assert_eq!((&h.bay, h.reissued_at), (&Bay::Empty, Some(t0)), "asking changed nothing");
        assert!(h.reissue(due).is_some());
        assert_eq!(h.reissued_at, Some(due));
        assert_eq!(h.suit(), Hangar::starter().suit());
    }

    #[test]
    fn a_tank_comes_home_no_fuller_than_it_went_out() {
        // Under anime rules the tank refills in flight: what it made out there isn't the stores'.
        let mut h = Hangar::starter();
        let l = h.launch().unwrap();
        let Bay::Out { suit } = h.bay.clone() else { panic!() };
        let mut home = home_as(&suit);
        home.propellant = suit.tank() as f32;
        h.came_home(&home);
        assert_eq!(h.suit().unwrap().propellant, l.propellant as u32, "launched with 1.8 t, home with 1.8 t");
        // Burnt down, it comes home with what's left, as ever.
        let _ = h.launch().unwrap();
        let Bay::Out { suit } = h.bay.clone() else { panic!() };
        let mut home = home_as(&suit);
        home.propellant = 700.0;
        h.came_home(&home);
        assert_eq!(h.suit().unwrap().propellant, 700);
    }

    #[test]
    fn a_sortie_brings_home_ore_salvage_and_bounty() {
        let mut h = Hangar::starter();
        let _ = h.launch().unwrap();
        let Bay::Out { suit } = h.bay.clone() else { panic!() };
        let mut home = home_as(&suit);
        home.cargo_kg = [1_200, 300, 0, 40];
        home.propellant = 900.0;
        home.parts[Part::ArmR as usize] = 0.0;
        home.bounty = 250;
        // Towing in an Argo hulk that still has its head, torso, right arm and legs.
        home.held = Some(ChunkDesc {
            kind: ChunkKind::Hulk { frame: FrameId::Argo, faction: Faction::Almagest, parts: 0b01_1011 },
            seed: 0,
            mass_kg: 5_000,
        });
        let note = h.came_home(&home);
        assert!(note.contains("BOUNTY 250"), "{note}");
        let s = h.suit().unwrap();
        assert_eq!(s.parts[Part::ArmR as usize], None);
        assert_eq!(s.propellant, 900);
        assert_eq!(h.stores.get(Item::Ore(Ore::NickelIron)), 1_200);
        // The hulk: its head, left arm and legs as worn parts; its torso as scrap titanium.
        let salvaged: Vec<(Part, u8)> = h.stores.parts().iter().map(|u| (u.part, u.condition)).collect();
        assert_eq!(salvaged, [(Part::Head, 40), (Part::ArmR, 40), (Part::Legs, 40)]);
        assert_eq!(
            h.stores.get(Item::Ore(Ore::Titanium)),
            300 + u64::from(part_mass_kg(FrameId::Argo, Part::Torso))
        );
        assert!(h.credits > 2_250 + FIRST_DRONE_CR, "and the arm made good: {}", h.credits);
        // Our right arm was shot off: the hulk's goes on in its place.
        h.fit(Item::Part(FrameId::Argo, Part::ArmR)).unwrap();
        assert_eq!(h.suit().unwrap().parts[Part::ArmR as usize], Some(40));
        assert!(h.fit(Item::Part(FrameId::Argo, Part::Head)).is_err(), "it has a head");
    }

    /// A sortie's payout sheet (`debrief`): the ore and salvage at the colony's values, the bounty,
    /// and what it cost, from the suit as it went out and as it came home; a loss writes it off.
    /// The first sortie, whole: the Board makes the harm good, and that's what the bay's crew ask to put
    /// the suit back, so a new pilot ends it with their suit as it launched and their pay in hand.
    #[test]
    fn the_crew_mend_a_suit_as_it_launched_for_what_the_sheet_says() {
        let mut h = Hangar::starter();
        h.fit(FIRST_RIFLE).unwrap();
        assert_eq!(h.mend_cr(), 0);
        assert!(h.mend().is_err(), "nothing to mend");
        let _ = h.launch().unwrap();
        let Bay::Out { suit: out } = h.bay.clone() else { panic!() };
        let mut home = home_as(&out);
        home.bounty = 250;
        // Home without its legs or its right arm (and the rifle on it), its left arm in rags.
        home.parts[Part::Legs as usize] = 0.0;
        home.parts[Part::ArmR as usize] = 0.0;
        home.parts[Part::ArmL as usize] *= 0.1;
        let (_, d) = h.came_home_debriefed(&home);
        assert_eq!(h.suit().unwrap().lacks(), ["RIGHT ARM", "LEGS"]);
        assert!(d.harm() > 0 && h.mend_cr() == d.harm(), "{} of {d:?}", h.mend_cr());
        let mended = h.clone();
        assert_eq!(h.mend().unwrap(), format!("MENDED: AS IT LAUNCHED · {} CR", thousands(d.harm())));
        let suit = h.suit().unwrap();
        assert_eq!((suit.parts, suit.mounts, suit.faults), (out.parts, out.mounts, out.faults));
        assert!(suit.lacks().is_empty() && h.mend_cr() == 0);
        assert_eq!(h.credits, 2_000 + 250 + FIRST_DRONE_CR, "and their pay in hand");
        // It launches, its guns loaded again.
        h.stores.add(MUNITIONS_ITEM, 1_000);
        assert!(h.launch().is_ok());

        // Without the credits: refused, whole.
        let mut h = mended.clone();
        h.credits = d.harm() - 1;
        let before = h.clone();
        assert!(h.mend().unwrap_err().contains("repair what you can"));
        assert_eq!(h, before);

        // Flown again unmended, and home as it went: the crew still know how it stood at first.
        let mut h = mended.clone();
        let ask = h.mend_cr();
        let _ = h.launch().unwrap();
        let Bay::Out { suit } = h.bay.clone() else { panic!() };
        let (_, d) = h.came_home_debriefed(&home_as(&suit));
        assert_eq!((d.harm(), h.mend_cr()), (0, ask));

        // What the pilot repairs themselves, or takes off, isn't asked for.
        let mut h = mended;
        h.stores.add(Item::Material(Material::Steel), 10_000);
        for m in Material::ALL {
            h.stores.add(Item::Material(m), 10_000);
        }
        h.repair(Some(Part::ArmL)).unwrap();
        let less = h.mend_cr();
        assert!(less < ask);
        h.strip(Slot::Part { part: Part::Head }).unwrap();
        assert_eq!(h.mend_cr(), less, "the head they took off themselves");
    }

    #[test]
    fn a_sortie_is_debriefed() {
        let mut h = Hangar::starter();
        let _ = h.launch().unwrap();
        let Bay::Out { suit } = h.bay.clone() else { panic!() };
        let mut home = home_as(&suit);
        home.cargo_kg = [1_200, 0, 0, 0];
        home.propellant = suit.propellant as f32 - 400.0;
        home.parts[Part::ArmR as usize] = 0.0;
        home.bounty = 250;
        home.held = Some(ChunkDesc {
            kind: ChunkKind::Limb { frame: FrameId::Argo, faction: Faction::Almagest, part: Part::Head },
            seed: 0,
            mass_kg: 600,
        });
        let (_, d) = h.came_home_debriefed(&home);
        let line = |what: &str| d.lines.iter().find(|l| l.what == what).map_or(0, |l| l.cr);
        let ore = Item::Ore(Ore::NickelIron);
        assert_eq!(line("BOUNTIES"), 250);
        // Their first drone: paid more for, once, and what was done to the suit made good.
        assert_eq!(line("YOUR FIRST DRONE"), FIRST_DRONE_CR as i64);
        assert_eq!(line("THE BOARD MAKES IT GOOD, ONCE"), d.harm() as i64);
        assert!(d.harm() > 0 && h.credits == 2_250 + FIRST_DRONE_CR + d.harm(), "{d:?}");
        assert_eq!(line("ORE"), worth(ore, value(ore), 1_200) as i64);
        let head = value(Item::Part(FrameId::Argo, Part::Head)) * u64::from(SALVAGED_LIMB) / 100;
        assert_eq!(line("SALVAGE"), head as i64);
        assert_eq!(line("PROPELLANT"), -(worth(PROPELLANT_ITEM, value(PROPELLANT_ITEM), 400) as i64));
        assert!(line("SHOT OFF") < 0, "its right arm: {d:?}");
        assert_eq!(d.net(), d.lines.iter().map(|l| l.cr).sum::<i64>());
        // Lost: the suit as it went out is written off, and the bounty paid.
        let _ = h.launch().unwrap();
        let Bay::Out { suit } = h.bay.clone() else { panic!() };
        let (_, d) = h.lost_debriefed(100);
        // (Nothing more for the second.)
        let lines: Vec<(&str, i64)> = d.lines.iter().map(|l| (l.what.as_str(), l.cr)).collect();
        assert_eq!(lines, [("BOUNTIES", 100), ("THE SUIT", -(crate::debrief::suit_worth(&suit) as i64))]);
    }

    /// The tugs bring an ejected pilot's wreck home: what's on it as salvage, its torso a part if it
    /// wasn't doomed (scrap if it was); nothing at all if there was nothing left to bring.
    #[test]
    fn the_tugs_bring_an_ejected_pilots_wreck_home() {
        let wreck = ChunkDesc {
            kind: ChunkKind::Hulk { frame: FrameId::Argo, faction: Faction::Colonies, parts: 0b11_0011 },
            seed: 0,
            mass_kg: 5_000,
        };
        let parts = |h: &Hangar| -> Vec<(Part, u8)> {
            h.stores.parts().iter().map(|u| (u.part, u.condition)).collect()
        };
        // Doomed: its torso is scrap, the rest worn parts.
        let mut h = Hangar::default();
        let notes = h.towed(Some(&wreck), false);
        assert!(notes[0].contains("TUGS BROUGHT YOUR WRECK HOME"), "{notes:?}");
        assert_eq!(parts(&h), [(Part::Head, 40), (Part::Legs, 40), (Part::Backpack, 40)]);
        assert_eq!(
            h.stores.get(Item::Ore(Ore::Titanium)),
            u64::from(part_mass_kg(FrameId::Argo, Part::Torso))
        );
        // Left whole: its torso comes home too, a suit to build on.
        let mut h = Hangar::default();
        h.towed(Some(&wreck), true);
        assert_eq!(parts(&h), [(Part::Head, 40), (Part::Torso, 40), (Part::Legs, 40), (Part::Backpack, 40)]);
        assert_eq!(h.stores.get(Item::Ore(Ore::Titanium)), 0);
        // Taken by someone else, or gone: nothing.
        let mut h = Hangar::default();
        let notes = h.towed(None, true);
        assert!(notes[0].contains("NOTHING"), "{notes:?}");
        assert!(h.stores.parts().is_empty());
    }

    /// The tugs bring the wreck of an ace a pilot downed, taken as its bounty: all of it salvage
    /// (an ace's torso is no pilot's own to build on); nothing if someone else got to it first.
    #[test]
    fn the_tugs_bring_an_aces_wreck_home() {
        let wreck = ChunkDesc {
            kind: ChunkKind::Hulk { frame: FrameId::Argo, faction: Faction::Almagest, parts: 0b11_0011 },
            seed: 0,
            mass_kg: 5_000,
        };
        let mut h = Hangar::default();
        let notes = h.towed_ace(Some(&wreck), "LYRA");
        assert_eq!(notes[0], "THE TUGS BROUGHT LYRA'S WRECK HOME");
        let parts: Vec<Part> = h.stores.parts().iter().map(|u| u.part).collect();
        assert_eq!(parts, [Part::Head, Part::Legs, Part::Backpack]);
        assert_eq!(
            h.stores.get(Item::Ore(Ore::Titanium)),
            u64::from(part_mass_kg(FrameId::Argo, Part::Torso))
        );
        let mut h = Hangar::default();
        let notes = h.towed_ace(None, "LYRA");
        assert_eq!(notes, ["THE TUGS FOUND NOTHING OF LYRA'S WRECK TO BRING HOME"]);
        assert!(h.stores.parts().is_empty());
    }

    #[test]
    fn building_a_suit_from_nothing() {
        let mut h = Hangar { credits: 10_000, ..Hangar::default() };
        assert!(h.fit(Item::Part(FrameId::Argo, Part::Head)).is_err(), "no torso yet");
        h.stores.add(Item::Part(FrameId::Argo, Part::Torso), 1);
        h.stores.add(Item::Part(FrameId::Argo, Part::ArmL), 1);
        h.stores.add(Item::Weapon(WeaponKind::BeamSaber), 1);
        h.stores.add(Item::Weapon(WeaponKind::MachineCannon), 1);
        assert!(h.fit(Item::Weapon(WeaponKind::BeamSaber)).is_err(), "no bay suit yet");
        h.fit(Item::Part(FrameId::Argo, Part::Torso)).unwrap();
        h.fit(Item::Part(FrameId::Argo, Part::ArmL)).unwrap();
        h.fit(Item::Weapon(WeaponKind::BeamSaber)).unwrap();
        h.fit(Item::Weapon(WeaponKind::MachineCannon)).unwrap();
        assert!(h.launch().is_err(), "a dry tank");
        h.stores.add(PROPELLANT_ITEM, 500);
        h.stores.add(MUNITIONS_ITEM, 50);
        let l = h.launch().unwrap();
        assert_eq!(l.parts.map(|p| p > 0.0), [false, true, true, false, false, false]);
        assert_eq!(l.mounts, 0b110);
        assert_eq!(l.ammo[1], 200, "half the munitions a full load takes");
        assert_eq!(l.propellant, 500.0);
    }

    #[test]
    fn stripping_takes_weapons_with_their_part_and_the_torso_last() {
        let mut h = Hangar::starter();
        assert!(h.strip(Slot::Part { part: Part::Torso }).is_err());
        let note = h.strip(Slot::Part { part: Part::ArmL }).unwrap();
        for w in [WeaponKind::MachineCannon, WeaponKind::BeamSaber] {
            assert!(note.contains(&format!("{} OFF", Item::Weapon(w).name().to_uppercase())), "{note}");
        }
        assert_eq!(h.stores.get(Item::Weapon(WeaponKind::MachineCannon)), 1);
        // Its 400 rounds went back as 100 kg of munitions.
        assert_eq!(h.stores.get(MUNITIONS_ITEM), 200);
        h.dismantle().unwrap();
        assert_eq!(h.bay, Bay::Empty);
        assert_eq!(h.stores.parts().len(), 6);
        h.fit(Item::Part(FrameId::Argo, Part::Torso)).unwrap();
        assert_eq!(h.suit().unwrap().parts[Part::Torso as usize], Some(60));
    }

    #[test]
    fn repairs_go_as_far_as_the_stores_allow() {
        let mut h = Hangar::starter();
        assert!(h.repair(Some(Part::Head)).is_err(), "no titanium alloy");
        h.stores.add(Item::Material(Material::TitaniumAlloy), 10_000);
        h.stores.add(Item::Material(Material::Steel), 10_000);
        h.stores.add(Item::Material(Material::Electronics), 3);
        let note = h.repair(Some(Part::Head)).unwrap();
        let head = h.suit().unwrap().parts[Part::Head as usize].unwrap();
        assert!(head > 70 && head < 100, "{note}");
        h.stores.add(Item::Material(Material::Electronics), 1_000);
        h.repair(None).unwrap();
        assert!(h.suit().unwrap().fitted().all(|(_, c)| c == 100));
        assert!(h.repair(None).is_err(), "nothing to repair");
    }

    #[test]
    fn crafting_takes_its_inputs_and_delivers_in_time() {
        let mut h = Hangar::default();
        let steel = Item::Material(Material::Steel);
        assert!(h.craft(steel, 2, 0, &Rules::default()).is_err());
        h.stores.add(Item::Ore(Ore::NickelIron), 250);
        let err = h.craft(steel, 3, 0, &Rules::default()).unwrap_err();
        assert!(err.contains("50 kg Nickel-iron ore"), "{err}");
        h.craft(steel, 2, 0, &Rules { craft_speed: 2.0, ..Rules::default() }).unwrap();
        assert_eq!(h.stores.get(Item::Ore(Ore::NickelIron)), 50);
        assert_eq!(h.settle(10), [(steel, 80)]);
        assert_eq!(h.settle(20), [(steel, 80)]);
        assert_eq!(h.stores.get(steel), 160);
        // The foundry charges.
        let g = Item::Material(Material::Siderium);
        h.stores.add(Item::Material(Material::TitaniumAlloy), 400);
        h.stores.add(Item::Ore(Ore::Exotics), 80);
        assert!(h.craft(g, 2, 30, &Rules::default()).unwrap_err().contains("800 cr"));
        h.credits = 1_000;
        h.craft(g, 2, 30, &Rules::default()).unwrap();
        assert_eq!(h.credits, 200);
        h.cancel_job(Station::Foundry, 0, 40).unwrap();
        assert_eq!(h.credits, 1_000);
        assert_eq!(h.stores.get(Item::Ore(Ore::Exotics)), 80);
    }

    #[test]
    fn trading_through_the_hangar_keeps_escrow_honest() {
        let mut ex = Exchange::new();
        let mut a = Hangar::starter();
        let mut b = Hangar { credits: 100_000, ..Hangar::default() };
        let ti = Item::Ore(Ore::Titanium);
        a.stores.add(ti, 1_000);
        assert!(a.trade(&mut ex, "a", ti, Side::Sell, 1, 2_000, false).is_err(), "only 1,000 kg");
        // Rest it above the colony's bid, so it waits for a pilot.
        a.trade(&mut ex, "a", ti, Side::Sell, 5_000, 1_000, true).unwrap();
        assert_eq!(a.stores.get(ti), 0);
        let credits = b.credits;
        let note = b.trade(&mut ex, "b", ti, Side::Buy, 6_000, 500, false).unwrap();
        assert!(note.contains("BOUGHT 500 kg"), "{note}");
        assert_eq!(b.stores.get(ti), 500);
        assert_eq!(b.credits, credits - 2_500, "at the resting price");
        let before = a.credits;
        a.collect(&mut ex, "a");
        assert_eq!(a.credits, before + 2_500 - 50);
        // Too poor: refused, and nothing taken.
        let mut c = Hangar::default();
        assert!(c.trade(&mut ex, "c", ti, Side::Buy, 6_000, 500, false).is_err());
        assert_eq!(c, Hangar::default());
    }

    #[test]
    fn it_round_trips_as_json() {
        let mut h = Hangar::starter();
        h.stores.add(Item::Ore(Ore::Volatiles), 100);
        h.craft(Item::Material(Material::Munitions), 1, 5, &Rules::default()).unwrap();
        let json = serde_json::to_string(&h).unwrap();
        assert_eq!(serde_json::from_str::<Hangar>(&json).unwrap(), h);
        // With nothing on a sortie's sheet it says nothing of it, and a hangar kept before there was
        // one reads as nothing.
        assert!(!json.contains("sortie_pay"), "{json}");
        h.board_paid("ACE LYRA".into(), 1_500);
        let json = serde_json::to_string(&h).unwrap();
        assert!(json.contains("sortie_pay"), "{json}");
        assert_eq!(serde_json::from_str::<Hangar>(&json).unwrap(), h);
        let mut old = serde_json::to_value(&h).unwrap();
        let o = old.as_object_mut().unwrap();
        assert!(o.remove("sortie_pay").is_some());
        // (And one kept while there was a flight certificate to have still reads.)
        o.insert("certified".into(), true.into());
        let old: Hangar = serde_json::from_str(&old.to_string()).unwrap();
        assert!(old.sortie_pay.is_empty());
        assert_eq!(Hangar { sortie_pay: h.sortie_pay.clone(), ..old }, h);
    }

    /// What the Charter Board pays for a sortie goes on its sheet, home or lost, once; the next
    /// launch starts a clean one, so what the Board pays late for the last stays off it.
    #[test]
    fn the_boards_pay_goes_on_the_sorties_sheet() {
        // (Not their first drone: that's a line of its own.)
        let mut h = Hangar { blooded: true, ..Hangar::starter() };
        h.board_paid("ACE LYRA".into(), 1_500);
        let _ = h.launch().unwrap();
        assert!(h.sortie_pay.is_empty(), "a new sortie, a new sheet");
        h.board_paid("PATROL #3".into(), 1_500);
        h.board_paid("ACE SAGITTA · AT THE BOARD".into(), 1_800);
        h.board_paid("NOTHING".into(), 0);
        assert_eq!(h.sortie_pay.len(), 2);
        let credits = h.credits;
        let Bay::Out { suit } = h.bay.clone() else { panic!() };
        let mut home = home_as(&suit);
        home.propellant -= 300.0;
        home.bounty = 250;
        let (_, d) = h.came_home_debriefed(&home);
        let lines: Vec<(&str, i64)> = d.lines.iter().map(|l| (l.what.as_str(), l.cr)).collect();
        assert_eq!(
            lines[..3],
            [("BOUNTIES", 250), ("PATROL #3", 1_500), ("ACE SAGITTA · AT THE BOARD", 1_800)]
        );
        assert!(lines.len() > 3 && lines[3..].iter().all(|l| l.1 < 0), "{lines:?}");
        assert_eq!(h.credits, credits + 250, "the sheet pays nothing itself: the Board did");
        assert!(h.sortie_pay.is_empty());
        // Lost: on that sheet too.
        let _ = h.launch().unwrap();
        h.board_paid("ACE DELPHINUS".into(), 2_000);
        let (_, d) = h.lost_debriefed(0);
        assert_eq!(d.lines[0], Line { what: "ACE DELPHINUS".into(), cr: 2_000 });
        assert_eq!(d.lines[1].what, "THE SUIT");
        assert!(h.sortie_pay.is_empty());
    }
}
