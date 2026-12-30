//! The suit standing in the bay: the parts its pilot has fitted, the weapons on its mounts, what's
//! loaded and what's in the tank.
//!
//! The torso is the suit (the cockpit and reactor), so a suit exists once a torso is fitted.
//! Anything else may be missing: a suit can launch with no arms, and flies as a suit that lost
//! them would (the simulation already knows how). A weapon needs the part it hangs on: shot off,
//! the part takes its weapon with it.
//!
//! Inside the parts are their systems (`bc_sim::content::systems`), which can be damaged or
//! failed ([`Faults`]), and on them the equipment fitted (`bc_sim::content::modules`), which goes
//! with its part.

use bc_proto::{FrameId, Part, WeaponKind};
use bc_sim::config::G0;
use bc_sim::content::modules::MOUNTS;
use bc_sim::content::salvage::{hold_kg, mass_without};
use bc_sim::content::{ArmSlot, Grade, Kit, Kits, ModuleKind, Modules, frame};
use bc_sim::flight::ion_thrust;
use bc_sim::sim::{Homecoming, Loadout};
use bc_sim::tuning::{flown, tank_cap, tuning};
use serde::{Deserialize, Serialize};

use crate::catalogue::{munitions_per_load, recipe, rounds_per_load, tank_kg};
use crate::faults::Faults;
use crate::item::{Item, line_serde, part_name, part_serde};
use crate::livery::Paint;
use crate::stores::PartUnit;
use crate::wear::Wear;
use crate::weathering::Weathering;

/// Where something is fitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Slot {
    Part {
        #[serde(with = "part_serde")]
        part: Part,
    },
    /// A loadout mount: 0 primary, 1 secondary, 2 melee.
    Mount { mount: u8 },
    /// An equipment mount (`bc_sim::content::modules::MOUNTS`: 0 the head, 1 and 2 the torso, 3
    /// the legs, 4 the backpack).
    Module { module: u8 },
}

/// A suit in the bay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suit {
    #[serde(with = "line_serde")]
    pub line: FrameId,
    /// Each fitted part's condition (1..=100 %), by [`Part`]; `None` where nothing is fitted.
    pub parts: [Option<u8>; Part::COUNT],
    /// Weapons fitted on the loadout's mounts.
    pub mounts: [bool; 3],
    /// Rounds loaded, per mount.
    pub ammo: [u16; 3],
    /// Propellant in the tank, kg.
    pub propellant: u32,
    /// What grade it is (`bc_sim::content::propellant`): Standard unless its pilot chose another.
    #[serde(default, skip_serializing_if = "is_standard", with = "grade_serde")]
    pub grade: Grade,
    /// What's damaged or failed inside the parts fitted.
    #[serde(default, skip_serializing_if = "Faults::is_empty")]
    pub faults: Faults,
    /// The equipment on each mount (`bc_sim::content::modules::MOUNTS`).
    #[serde(default, with = "equipment_serde")]
    pub modules: [Option<ModuleKind>; MODULE_MOUNTS],
    /// Out in the sector: the consumables in its rack, per kind (`bc_sim::content::Kit`). They're
    /// loaded from the stores at launch, and what's left goes back when it docks.
    #[serde(default, skip_serializing_if = "no_kits")]
    pub kits: [u8; Kit::COUNT],
    /// What its systems have been through since they were last overhauled or serviced.
    #[serde(default, skip_serializing_if = "Wear::is_none")]
    pub wear: Wear,
    /// What it has been through all its life, as its paint shows it.
    #[serde(default, skip_serializing_if = "Weathering::is_new")]
    pub weathering: Weathering,
    /// How its pilot painted it at the maintenance console (`crate::livery`): none, its frame's
    /// own livery. A slug this build doesn't know reads as the frame's own (`read_leniently`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::livery::read_leniently"
    )]
    pub paint: Option<Paint>,
}

fn no_kits(k: &[u8; Kit::COUNT]) -> bool {
    k.iter().all(|n| *n == 0)
}

fn is_standard(g: &Grade) -> bool {
    *g == Grade::Standard
}

/// Serde for a propellant grade as its slug.
pub mod grade_serde {
    use bc_sim::content::Grade;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(g: &Grade, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(g.slug())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Grade, D::Error> {
        let slug = String::deserialize(d)?;
        Grade::from_slug(&slug).ok_or_else(|| serde::de::Error::custom(format!("no such grade: {slug}")))
    }
}

/// Equipment mounts on a suit.
pub const MODULE_MOUNTS: usize = MOUNTS.len();

/// Serde for the equipment mounts as their slugs (`null` for an empty mount).
mod equipment_serde {
    use super::MODULE_MOUNTS;
    use bc_sim::content::ModuleKind;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(
        m: &[Option<ModuleKind>; MODULE_MOUNTS],
        s: S,
    ) -> Result<S::Ok, S::Error> {
        m.iter().map(|k| k.map(|k| k.slug())).collect::<Vec<_>>().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<[Option<ModuleKind>; MODULE_MOUNTS], D::Error> {
        let v = Vec::<Option<String>>::deserialize(d)?;
        let mut out = [None; MODULE_MOUNTS];
        for (o, k) in out.iter_mut().zip(v) {
            *o = match k {
                Some(slug) => Some(
                    ModuleKind::from_slug(&slug)
                        .ok_or_else(|| serde::de::Error::custom(format!("no such module: {slug}")))?,
                ),
                None => None,
            };
        }
        Ok(out)
    }
}

/// The frame line a form belongs to (Aquila is Altair).
pub fn line_of(frame_id: FrameId) -> FrameId {
    match frame_id {
        FrameId::Aquila => FrameId::Altair,
        f => f,
    }
}

impl Suit {
    /// A suit built on `torso`: nothing else fitted yet, dry.
    pub fn on(torso: PartUnit) -> Self {
        let mut parts = [None; Part::COUNT];
        parts[Part::Torso as usize] = Some(torso.condition.clamp(1, 100));
        Self {
            line: torso.line,
            parts,
            mounts: [false; 3],
            ammo: [0; 3],
            propellant: 0,
            grade: Grade::Standard,
            faults: Faults::NONE.with_part(Part::Torso, torso.faults),
            modules: [None; MODULE_MOUNTS],
            kits: [0; Kit::COUNT],
            wear: Wear::default(),
            weathering: Weathering::default(),
            paint: None,
        }
    }

    /// A new suit of `line`, everything fitted, loaded and fuelled.
    pub fn complete(line: FrameId) -> Self {
        let full = Loadout::full(line);
        Self {
            line,
            parts: [Some(100); Part::COUNT],
            mounts: [true; 3],
            ammo: full.ammo,
            propellant: tank_kg(line),
            grade: Grade::Standard,
            faults: Faults::NONE,
            modules: [None; MODULE_MOUNTS],
            kits: [0; Kit::COUNT],
            wear: Wear::default(),
            weathering: Weathering::default(),
            paint: None,
        }
        .with_mounts_of_its_loadout()
    }

    /// Clears mounts the frame doesn't have (a frame with two weapons has no third mount).
    fn with_mounts_of_its_loadout(mut self) -> Self {
        for m in 0..3 {
            self.mounts[m] &= self.weapon_on(m).is_some();
        }
        self
    }

    /// The weapon mount `m` carries on this frame.
    pub fn weapon_on(&self, m: usize) -> Option<WeaponKind> {
        frame(self.line).loadout.get(m).copied().flatten().map(|mount| mount.weapon)
    }

    fn mount_arm(&self, m: usize) -> Option<ArmSlot> {
        frame(self.line).loadout.get(m).copied().flatten().map(|mount| mount.arm)
    }

    /// Whether the part a mount hangs on is fitted (both arms, for a two-handed weapon).
    pub fn mount_has_its_part(&self, m: usize) -> bool {
        match self.mount_arm(m) {
            Some(ArmSlot::Both) => {
                self.parts[Part::ArmL as usize].is_some() && self.parts[Part::ArmR as usize].is_some()
            }
            Some(arm) => self.parts[arm.part() as usize].is_some(),
            None => false,
        }
    }

    /// Where `item` would go on this suit, if it fits and that place is free.
    pub fn slot_for(&self, item: Item) -> Option<Slot> {
        match item {
            Item::Part(line, part) if line == self.line && self.parts[part as usize].is_none() => {
                Some(Slot::Part { part })
            }
            Item::Weapon(w) => (0..3)
                .find(|m| self.weapon_on(*m) == Some(w) && !self.mounts[*m])
                .map(|m| Slot::Mount { mount: m as u8 }),
            // On a free mount of its own part (fitted), and only one of each kind.
            Item::Module(k)
                if !self.modules.contains(&Some(k)) && self.parts[k.part() as usize].is_some() =>
            {
                (0..MODULE_MOUNTS)
                    .find(|m| MOUNTS[*m] == k.part() && self.modules[*m].is_none())
                    .map(|m| Slot::Module { module: m as u8 })
            }
            _ => None,
        }
    }

    /// The equipment as the simulation carries it (only what's on parts fitted).
    pub fn equipment(&self) -> Modules {
        let mut m = Modules::NONE;
        for (k, kind) in self.modules.iter().enumerate() {
            if self.parts[MOUNTS[k] as usize].is_some() {
                m.set(k, *kind);
            }
        }
        m.clean()
    }

    /// The tank's size, kg (bigger with an auxiliary or extended tank): what the simulation fills
    /// it to (`tuning::tank_cap`), to the kilogram below.
    pub fn tank(&self) -> u32 {
        let t = tuning(self.gone(), self.faults.0, self.equipment());
        tank_cap(frame(self.line), &t).floor() as u32
    }

    /// Rounds a full load holds on mount `m` (0: it fires energy, or it's a blade).
    pub fn full_load(&self, m: usize) -> u16 {
        self.weapon_on(m).filter(|w| munitions_per_load(*w) > 0).map_or(0, rounds_per_load)
    }

    /// What the simulation launches.
    pub fn loadout(&self) -> Loadout {
        let mut parts = [0.0; Part::COUNT];
        for (f, c) in parts.iter_mut().zip(self.parts) {
            *f = c.map_or(0.0, |c| f32::from(c) / 100.0);
        }
        let mut mounts = 0u8;
        for (m, fitted) in self.mounts.iter().enumerate() {
            if *fitted {
                mounts |= 1 << m;
            }
        }
        Loadout {
            parts,
            mounts,
            ammo: self.ammo,
            propellant: self.propellant as f32,
            grade: self.grade,
            systems: self.faults.0,
            modules: self.equipment(),
            kits: self.rack(),
        }
    }

    /// The rack as the simulation carries it.
    pub fn rack(&self) -> Kits {
        let mut k = Kits::NONE;
        for kit in Kit::ALL {
            k.set(kit, self.kits[kit as usize]);
        }
        k
    }

    /// The suit as it came home: parts worn or gone (a weapon goes with the part it hung on),
    /// rounds fired, propellant burnt.
    pub fn came_home(&mut self, home: &Homecoming) {
        for (c, f) in self.parts.iter_mut().zip(home.parts) {
            *c = c.and_then(|_| (f > 0.0).then(|| ((f * 100.0).round() as u8).clamp(1, 100)));
        }
        // The torso is the suit: it came home, so it's there.
        let torso = &mut self.parts[Part::Torso as usize];
        *torso = Some(torso.unwrap_or(1));
        // Inside the parts that came home, their systems as they came; the rest went with theirs.
        let came = Faults(home.systems);
        for part in Part::ALL {
            let now = if self.parts[part as usize].is_some() { came.of_part(part) } else { Faults::NONE };
            self.faults = self.faults.with_part(part, now);
        }
        for (k, m) in self.modules.iter_mut().enumerate() {
            if self.parts[MOUNTS[k] as usize].is_none() || home.modules.get(k) != *m {
                *m = None;
            }
        }
        for m in 0..3 {
            self.mounts[m] = self.mounts[m] && home.mounts & (1 << m) != 0 && self.mount_has_its_part(m);
            self.ammo[m] = if self.mounts[m] { home.ammo[m].min(self.full_load(m)) } else { 0 };
        }
        // No more than it went out with: under anime rules the tank fills itself back up in
        // flight, and what it made out there isn't the stores' to keep.
        self.propellant = (home.propellant.max(0.0) as u32).min(self.tank()).min(self.propellant);
        self.grade = home.grade;
    }

    /// Parts fitted, and how many of them are worn.
    pub fn fitted(&self) -> impl Iterator<Item = (Part, u8)> + '_ {
        Part::ALL.into_iter().zip(self.parts).filter_map(|(p, c)| c.map(|c| (p, c)))
    }

    /// What it would launch without that a pilot would miss: the parts not on it, and its main weapon
    /// (not when that's for want of its arm), by name.
    pub fn lacks(&self) -> Vec<String> {
        let mut out: Vec<String> = Part::ALL
            .into_iter()
            .filter(|p| self.parts[*p as usize].is_none())
            .map(|p| part_name(p).to_uppercase())
            .collect();
        if !self.mounts[0]
            && self.mount_has_its_part(0)
            && let Some(w) = self.weapon_on(0)
        {
            out.push(Item::Weapon(w).name().to_uppercase());
        }
        out
    }

    /// The suit's value as parts and weapons, at new prices, scaled by condition.
    pub fn items(&self) -> Vec<(Item, u8)> {
        let mut v: Vec<(Item, u8)> = self.fitted().map(|(p, c)| (Item::Part(self.line, p), c)).collect();
        for m in 0..3 {
            if let (true, Some(w)) = (self.mounts[m], self.weapon_on(m)) {
                v.push((Item::Weapon(w), 100));
            }
        }
        v.extend(self.modules.iter().flatten().map(|k| (Item::Module(*k), 100)));
        v
    }
}

/// A suit's stat sheet as it would launch with a full tank: what its parts, systems and
/// equipment make of its frame (`bc_sim::tuning`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Stats {
    /// Delta-v on a full tank, m/s.
    pub delta_v: f32,
    /// Acceleration on the main engines, full, and boosting, g.
    pub accel_g: f32,
    pub boost_g: f32,
    /// Sensor range, m, and the signature others see (1: the frame's).
    pub sensor_m: f32,
    pub signature: f32,
    /// Energy capacity and regeneration, /s; heat shed, /s.
    pub energy: f32,
    pub regen: f32,
    pub heat: f32,
    /// The hold, the tank and the suit full, kg.
    pub hold_kg: u32,
    pub tank_kg: u32,
    pub mass_kg: u32,
    /// Under anime rules, how long a full tank boosts straight ahead, s.
    pub boost_s: f32,
    /// An ion drive's thrust on the suit full, g (0: none).
    pub ion_g: f32,
    /// Sustained G the pilot bears.
    pub g_tolerance: f32,
    /// Damage taken, of the frame's own.
    pub armour: f32,
}

impl Suit {
    /// The parts not fitted, a bit per [`Part`].
    pub fn gone(&self) -> u8 {
        let mut gone = 0;
        for p in Part::ALL {
            if self.parts[p as usize].is_none() {
                gone |= 1 << p as u8;
            }
        }
        gone
    }

    /// Its stat sheet.
    pub fn stats(&self) -> Stats {
        let spec = frame(self.line);
        let gone = self.gone();
        let t = flown(gone, self.faults.0, self.equipment(), 0, bc_sim::content::body::Fed::Fed, self.grade);
        let tank = self.tank();
        let dry = mass_without(self.line, gone) + t.module_kg;
        let wet = dry + tank;
        let g = |n: f32| n / (wet as f32 * G0);
        let boost = if t.boost >= 1.0 { spec.boost_mult } else { 1.0 + (spec.boost_mult - 1.0) * t.boost };
        let boosting = spec.main_thrust * t.main * boost;
        Stats {
            delta_v: spec.isp * t.isp * G0 * (wet as f32 / dry.max(1) as f32).ln(),
            accel_g: g(spec.main_thrust * t.main),
            boost_g: g(spec.main_thrust * t.main * boost),
            sensor_m: spec.sensor_range * t.sensor,
            signature: spec.signature * t.signature,
            energy: spec.energy_cap * t.energy_cap,
            regen: spec.energy_regen * t.regen,
            heat: spec.heat_dissipation * t.heat,
            hold_kg: hold_kg(self.line) + t.hold_kg,
            tank_kg: tank,
            mass_kg: wet,
            ion_g: g(ion_thrust(spec) * t.ion),
            boost_s: if boosting > 0.0 {
                tank as f32 * spec.exhaust_velocity() * t.isp / boosting
            } else {
                0.0
            },
            g_tolerance: t.g_tolerance,
            armour: spec.armor * t.armor,
        }
    }
}

/// What it takes to bring a `line` `part` from `from` % to `to` %: its recipe's materials in
/// proportion, at 60% (the frame is there; only the armour and wiring are new). Rounded up.
pub fn repair_cost(line: FrameId, part: Part, from: u8, to: u8) -> Vec<(Item, u64)> {
    let Some(r) = recipe(Item::Part(line, part)) else { return Vec::new() };
    let missing = u64::from(to.saturating_sub(from).min(100));
    r.inputs
        .iter()
        .map(|(item, qty)| (*item, (qty * missing * 60).div_ceil(100 * 100)))
        .filter(|(_, q)| *q > 0)
        .collect()
}

/// What melting down `item` at `condition` % gives back: half of what went into it, as worn as
/// it is. Rounded down.
pub fn scrap_yield(item: Item, condition: u8) -> Vec<(Item, u64)> {
    let Some(r) = recipe(item) else { return Vec::new() };
    if item.bulk() {
        return Vec::new();
    }
    let c = u64::from(condition.min(100));
    r.inputs.iter().map(|(i, qty)| (*i, qty * c * 50 / (100 * 100))).filter(|(_, q)| *q > 0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::Material;

    fn home(suit: &Suit) -> Homecoming {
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

    /// An ion drive's thrust on the stat sheet: 0.1 g of the frame on a full tank, a little less
    /// of the suit carrying it.
    #[test]
    fn the_stat_sheet_shows_an_ion_drive() {
        let mut s = Suit::complete(FrameId::Argo);
        assert_eq!(s.stats().ion_g, 0.0);
        s.modules[4] = Some(ModuleKind::IonDrive);
        let g = s.stats().ion_g;
        assert!(g > 0.09 && g < 0.1, "{g}");
    }

    /// A purer grade goes further: delta-v and boost by its specific impulse. A suit is written
    /// with its grade only when it isn't Standard, and one written before grades flies Standard.
    #[test]
    fn a_purer_grade_goes_further_and_old_suits_fly_standard() {
        let mut s = Suit::complete(FrameId::Argo);
        let standard = s.stats();
        assert!((standard.boost_s - 48.0).abs() < 1.0, "an Argo's tank boosts 48 s: {standard:?}");
        s.grade = Grade::Refined;
        let refined = s.stats();
        s.grade = Grade::UltraPure;
        let ultra = s.stats();
        assert!((refined.delta_v / standard.delta_v - 1.15).abs() < 1e-3, "{refined:?}");
        assert!((ultra.delta_v / standard.delta_v - 1.35).abs() < 1e-3, "{ultra:?}");
        assert!((ultra.boost_s / standard.boost_s - 1.35).abs() < 1e-3, "{ultra:?}");
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["grade"], "ultra");
        assert_eq!(serde_json::from_value::<Suit>(json).unwrap().grade, Grade::UltraPure);
        let old = serde_json::to_value(Suit::complete(FrameId::Argo)).unwrap();
        assert!(old.get("grade").is_none(), "{old}");
        assert_eq!(serde_json::from_value::<Suit>(old).unwrap().grade, Grade::Standard);
    }

    #[test]
    fn a_complete_suit_launches_whole_and_comes_home_as_it_left() {
        for line in crate::item::LINES {
            let suit = Suit::complete(line);
            let l = suit.loadout();
            assert_eq!(l, Loadout::full(line), "{line:?}");
            let mut back = suit.clone();
            back.came_home(&home(&suit));
            assert_eq!(back, suit, "{line:?}");
        }
    }

    #[test]
    fn worn_parts_round_trip_through_the_simulation_exactly() {
        let mut suit = Suit::complete(FrameId::Argo);
        suit.parts = [Some(55), Some(61), None, Some(33), Some(100), Some(7)];
        let mut back = suit.clone();
        back.came_home(&home(&suit));
        assert_eq!(back.parts, suit.parts);
    }

    #[test]
    fn a_part_shot_off_takes_its_weapon() {
        let mut suit = Suit::complete(FrameId::Argo);
        let mut h = home(&suit);
        // The Argo's left arm holds the machine cannon and the saber.
        h.parts[Part::ArmL as usize] = 0.0;
        h.ammo[1] = 120;
        suit.came_home(&h);
        assert_eq!(suit.parts[Part::ArmL as usize], None);
        assert_eq!(suit.mounts, [true, false, false]);
        assert_eq!(suit.ammo[1], 0);
        // A new arm has a free mount for the cannon.
        let mut s = suit.clone();
        s.parts[Part::ArmL as usize] = Some(100);
        assert_eq!(s.slot_for(Item::Weapon(WeaponKind::MachineCannon)), Some(Slot::Mount { mount: 1 }));
        assert_eq!(s.slot_for(Item::Weapon(WeaponKind::BeamRifle)), None, "already fitted");
        assert_eq!(s.slot_for(Item::Weapon(WeaponKind::HeavyBeamRifle)), None, "not an Argo's");
        assert_eq!(s.slot_for(Item::Part(FrameId::Altair, Part::ArmL)), None, "another line's");
    }

    #[test]
    fn repairs_cost_in_proportion_and_scrap_gives_half_back() {
        let full = repair_cost(FrameId::Argo, Part::Torso, 0, 100);
        let half = repair_cost(FrameId::Argo, Part::Torso, 50, 100);
        let r = recipe(Item::Part(FrameId::Argo, Part::Torso)).unwrap();
        for ((item, f), (_, h)) in full.iter().zip(&half) {
            let need = r.inputs.iter().find(|(i, _)| i == item).unwrap().1;
            assert_eq!(*f, (need * 60).div_ceil(100));
            assert!(*h * 2 >= *f && *h * 2 <= *f + 1, "{item}: {h} vs {f}");
        }
        assert!(repair_cost(FrameId::Argo, Part::Head, 100, 100).is_empty());
        let scrap = scrap_yield(Item::Part(FrameId::Argo, Part::Torso), 100);
        let steel = scrap.iter().find(|(i, _)| *i == Item::Material(Material::Steel)).unwrap().1;
        let need = r.inputs.iter().find(|(i, _)| *i == Item::Material(Material::Steel)).unwrap().1;
        assert_eq!(steel, need / 2);
        assert!(scrap_yield(Item::Material(Material::Steel), 100).is_empty());
    }
}
