//! A sortie's payout sheet (`docs/DESIGN.md`, "The debrief"; after Armored Core VI's mission
//! payout and X-Wing's debrief): what the sortie earned and what it cost, each at the colony's
//! values (`catalogue::value`), and the net. The hangar works it out as a sortie ends
//! (`Hangar::came_home`, `Hangar::lost`), and it goes to the pilot with the sortie's news
//! (`wire::Update::Sortie`).

use bc_sim::content::System;
use bc_sim::content::kits::Kit;
use serde::{Deserialize, Serialize};

use crate::catalogue::{MUNITIONS_ITEM, munitions_per_load, propellant_item, value, worth};
use crate::faults::overhaul_cost;
use crate::item::Item;
use crate::stores::Stores;
use crate::suit::{Suit, repair_cost};

/// What a sortie came to, line by line.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Debrief {
    /// What it earned (credits, positive) and what it cost (negative), in order. Lines that come
    /// to nothing are left out.
    pub lines: Vec<Line>,
}

/// One line of a [`Debrief`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub what: String,
    pub cr: i64,
}

/// What was done to a suit between how it stood (`was`) and how it stands (`is`), CR at the colony's
/// values: what a sortie's sheet charges it, and what the bay's crew ask to put it back
/// ([`crate::hangar::Hangar::mend`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Harm {
    /// Bringing the parts still on it back to how they were.
    pub armour: u64,
    /// Overhauling the systems in them that are worse.
    pub systems: u64,
    /// The parts gone, each as worn as it was, and the weapons and equipment gone with them.
    pub lost: u64,
}

impl Harm {
    pub fn between(was: &Suit, is: &Suit) -> Self {
        let mut h = Self::default();
        let costs = |needs: Vec<(Item, u64)>| -> u64 {
            needs.iter().map(|(item, q)| worth(*item, value(*item), *q)).sum()
        };
        for part in bc_proto::Part::ALL {
            match (was.parts[part as usize], is.parts[part as usize]) {
                (Some(a), Some(b)) => {
                    h.armour += costs(repair_cost(was.line, part, b, a));
                    for sys in System::of_part(part) {
                        if is.faults.level(sys) > was.faults.level(sys) {
                            h.systems += costs(overhaul_cost(was.line, is.faults.level(sys)));
                        }
                    }
                }
                // Shot off: the part, as worn as it was.
                (Some(a), None) => h.lost += value(Item::Part(was.line, part)) * u64::from(a) / 100,
                _ => {}
            }
        }
        for m in 0..3 {
            if let (true, false, Some(w)) = (was.mounts[m], is.mounts[m], was.weapon_on(m)) {
                h.lost += value(Item::Weapon(w));
            }
        }
        for (a, b) in was.modules.iter().zip(is.modules) {
            if let (Some(k), None) = (a, b) {
                h.lost += value(Item::Module(*k));
            }
        }
        h
    }

    pub fn total(&self) -> u64 {
        self.armour + self.systems + self.lost
    }
}

impl Debrief {
    /// The sortie's net, credits.
    pub fn net(&self) -> i64 {
        self.lines.iter().map(|l| l.cr).sum()
    }

    /// What was done to the suit that came home, CR ([`Harm`]'s lines).
    pub fn harm(&self) -> u64 {
        let harm = |l: &&Line| matches!(l.what.as_str(), "ARMOUR" | "SYSTEMS" | "SHOT OFF");
        self.lines.iter().filter(harm).map(|l| l.cr.unsigned_abs()).sum()
    }

    fn earned(&mut self, what: &str, cr: u64) {
        if cr > 0 {
            self.lines.push(Line { what: what.into(), cr: i64::try_from(cr).unwrap_or(i64::MAX) });
        }
    }

    /// What the Charter Board paid for the sortie (a patrol flown, an ace's bounty): earned, so it
    /// goes after what's already earned and before the first cost. Nothing, if it comes to
    /// nothing.
    pub fn paid(&mut self, what: &str, cr: u64) {
        if cr == 0 {
            return;
        }
        let at = self.lines.iter().position(|l| l.cr < 0).unwrap_or(self.lines.len());
        self.lines.insert(at, Line { what: what.into(), cr: i64::try_from(cr).unwrap_or(i64::MAX) });
    }

    fn spent(&mut self, what: &str, cr: u64) {
        if cr > 0 {
            self.lines.push(Line { what: what.into(), cr: -i64::try_from(cr).unwrap_or(i64::MAX) });
        }
    }

    /// A sortie the suit came home from: `out` as it launched, `back` as it docked, with
    /// `kits_back` of its rack unused. It earned `bounty`, and brought home `ore` and `salvage`
    /// (their worth).
    pub fn docked(
        out: &Suit,
        back: &Suit,
        kits_back: &[u8; Kit::COUNT],
        bounty: u32,
        ore: u64,
        salvage: u64,
    ) -> Self {
        let mut d = Self::default();
        d.earned("BOUNTIES", u64::from(bounty));
        d.earned("ORE", ore);
        d.earned("SALVAGE", salvage);
        // What it burnt, of its own grade (under anime rules the tank tops itself up out there, so
        // never more than it went out with).
        let burnt = out.propellant.saturating_sub(back.propellant);
        let fuel = propellant_item(out.grade);
        d.spent("PROPELLANT", worth(fuel, value(fuel), u64::from(burnt)));
        // Rounds fired, or lost with their mount.
        let mut fired = [0u16; 3];
        for (m, f) in fired.iter_mut().enumerate() {
            let left = if back.mounts[m] { back.ammo[m] } else { 0 };
            *f = out.ammo[m].saturating_sub(left);
        }
        d.spent("ROUNDS", rounds_worth(out, &fired));
        let used: u64 = Kit::ALL
            .into_iter()
            .map(|k| {
                value(Item::Kit(k)) * u64::from(out.kits[k as usize].saturating_sub(kits_back[k as usize]))
            })
            .sum();
        d.spent("THE RACK", used);
        let harm = Harm::between(out, back);
        d.spent("ARMOUR", harm.armour);
        d.spent("SYSTEMS", harm.systems);
        d.spent("SHOT OFF", harm.lost);
        d
    }

    /// A sortie the suit was lost on: `out` as it launched (if the hangar knew it). It earned
    /// `bounty`.
    pub fn lost(out: Option<&Suit>, bounty: u32) -> Self {
        let mut d = Self::default();
        d.earned("BOUNTIES", u64::from(bounty));
        if let Some(suit) = out {
            d.spent("THE SUIT", suit_worth(suit));
        }
        d
    }
}

/// Rounds `rounds` per mount of `suit`'s guns are worth (as munitions).
fn rounds_worth(suit: &Suit, rounds: &[u16; 3]) -> u64 {
    (0..3)
        .filter_map(|m| {
            let w = suit.weapon_on(m)?;
            let full = suit.full_load(m);
            if !suit.mounts[m] || full == 0 {
                return None;
            }
            let kg = u64::from(rounds[m].min(full)) * munitions_per_load(w) / u64::from(full);
            Some(worth(MUNITIONS_ITEM, value(MUNITIONS_ITEM), kg))
        })
        .sum()
}

/// What a suit is worth as it stands: its parts as worn as they are, its weapons and equipment,
/// and what's in its tank, its guns and its rack.
pub fn suit_worth(suit: &Suit) -> u64 {
    let fitted: u64 = suit.items().iter().map(|(item, c)| value(*item) * u64::from(*c) / 100).sum();
    let fuel = propellant_item(suit.grade);
    let tank = worth(fuel, value(fuel), u64::from(suit.propellant));
    let rack: u64 =
        Kit::ALL.into_iter().map(|k| value(Item::Kit(k)) * u64::from(suit.kits[k as usize])).sum();
    fitted + tank + rounds_worth(suit, &suit.ammo) + rack
}

/// What stores are worth: bulk goods by the tonne, the rest by the piece, parts as worn as they
/// are.
pub fn stores_worth(stores: &Stores) -> u64 {
    let stock: u64 = stores.stock().map(|(item, q)| worth(item, value(item), q)).sum();
    let parts: u64 = stores.parts().iter().map(|u| value(u.item()) * u64::from(u.condition) / 100).sum();
    stock + parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::{PROPELLANT_ITEM, rounds_per_load};
    use bc_proto::{FrameId, Part};
    use bc_sim::content::Grade;

    fn line(d: &Debrief, what: &str) -> i64 {
        d.lines.iter().find(|l| l.what == what).map_or(0, |l| l.cr)
    }

    #[test]
    fn a_sortie_home_is_paid_and_charged_for_what_it_did() {
        let out = Suit::complete(FrameId::Argo);
        let mut back = out.clone();
        // It burnt 500 kg, fired a third of its machine cannon's rounds, used its stim, took its
        // torso down to 70% and lost its left arm, with the machine cannon on it.
        back.propellant = out.propellant - 500;
        back.ammo[1] = out.ammo[1] - out.ammo[1] / 3;
        back.parts[Part::Torso as usize] = Some(70);
        back.parts[Part::ArmL as usize] = None;
        back.mounts[1] = false;
        back.ammo[1] = 0;
        let mut out_kits = out.clone();
        out_kits.kits[Kit::Stim as usize] = 1;
        let d = Debrief::docked(&out_kits, &back, &[0; Kit::COUNT], 400, 1_000, 0);
        assert_eq!(line(&d, "BOUNTIES"), 400);
        assert_eq!(line(&d, "ORE"), 1_000);
        assert_eq!(line(&d, "SALVAGE"), 0, "a line that comes to nothing is left out");
        assert!(d.lines.iter().all(|l| l.cr != 0));
        let burnt = worth(PROPELLANT_ITEM, value(PROPELLANT_ITEM), 500) as i64;
        assert_eq!(line(&d, "PROPELLANT"), -burnt);
        // The rounds lost with the arm count as spent too: all of the load it went out with.
        let w = out.weapon_on(1).unwrap();
        let kg = u64::from(out.ammo[1]) * munitions_per_load(w) / u64::from(rounds_per_load(w));
        assert_eq!(line(&d, "ROUNDS"), -(worth(MUNITIONS_ITEM, value(MUNITIONS_ITEM), kg) as i64));
        assert_eq!(line(&d, "THE RACK"), -(value(Item::Kit(Kit::Stim)) as i64));
        assert!(line(&d, "ARMOUR") < 0);
        let arm = value(Item::Part(FrameId::Argo, Part::ArmL)) + value(Item::Weapon(w));
        assert_eq!(line(&d, "SHOT OFF"), -(arm as i64));
        assert_eq!(d.net(), d.lines.iter().map(|l| l.cr).sum::<i64>());
    }

    /// The propellant a sortie burnt is charged at what it was: a purer grade costs more.
    #[test]
    fn propellant_is_charged_at_its_grade() {
        let charged = |grade: Grade| {
            let out = Suit { grade, ..Suit::complete(FrameId::Argo) };
            let back = Suit { propellant: out.propellant - 500, ..out.clone() };
            -line(&Debrief::docked(&out, &back, &[0; Kit::COUNT], 0, 0, 0), "PROPELLANT")
        };
        let refined = propellant_item(Grade::Refined);
        assert_eq!(charged(Grade::Refined), worth(refined, value(refined), 500) as i64);
        assert!(charged(Grade::UltraPure) > charged(Grade::Refined));
        assert!(charged(Grade::Refined) > charged(Grade::Standard));
    }

    /// The Charter Board's pay for a sortie (a patrol flown, an ace's bounty) is earned: after
    /// what the sortie earned itself and before its costs, and in the net; nothing, if nothing.
    #[test]
    fn the_boards_pay_goes_before_the_costs() {
        let out = Suit::complete(FrameId::Argo);
        let back = Suit { propellant: out.propellant - 500, ..out.clone() };
        let mut d = Debrief::docked(&out, &back, &[0; Kit::COUNT], 400, 0, 0);
        let fuel = line(&d, "PROPELLANT");
        assert!(fuel < 0);
        d.paid("PATROL #3 · AT THE BOARD", 1_500);
        d.paid("ACE LYRA", 0);
        d.paid("ACE SAGITTA", 1_800);
        let lines: Vec<(&str, i64)> = d.lines.iter().map(|l| (l.what.as_str(), l.cr)).collect();
        assert_eq!(
            lines,
            [
                ("BOUNTIES", 400),
                ("PATROL #3 · AT THE BOARD", 1_500),
                ("ACE SAGITTA", 1_800),
                ("PROPELLANT", fuel)
            ]
        );
        assert_eq!(d.net(), 400 + 1_500 + 1_800 + fuel);
        // A sheet with nothing on it yet, or no costs: at its end.
        let mut d = Debrief::lost(None, 0);
        d.paid("ACE LYRA", 1_500);
        d.paid("PATROL #4", 1_000);
        let lines: Vec<(&str, i64)> = d.lines.iter().map(|l| (l.what.as_str(), l.cr)).collect();
        assert_eq!(lines, [("ACE LYRA", 1_500), ("PATROL #4", 1_000)]);
        assert_eq!(d.net(), 2_500);
    }

    #[test]
    fn a_suit_lost_is_written_off() {
        let out = Suit::complete(FrameId::Argo);
        let d = Debrief::lost(Some(&out), 250);
        assert_eq!(line(&d, "BOUNTIES"), 250);
        assert_eq!(line(&d, "THE SUIT"), -(suit_worth(&out) as i64));
        assert!(suit_worth(&out) > 10_000, "a whole Argo is worth something");
        // A loss the hangar can't account for: just what it earned.
        assert_eq!(Debrief::lost(None, 0).lines, vec![]);
    }

    #[test]
    fn stores_are_worth_their_goods_and_their_parts_as_worn() {
        let mut s = Stores::default();
        assert_eq!(stores_worth(&s), 0);
        s.add(PROPELLANT_ITEM, 2_000);
        s.add_part(crate::stores::PartUnit {
            condition: 50,
            ..crate::stores::PartUnit::new(FrameId::Argo, Part::Head)
        });
        let head = value(Item::Part(FrameId::Argo, Part::Head)) / 2;
        assert_eq!(stores_worth(&s), worth(PROPELLANT_ITEM, value(PROPELLANT_ITEM), 2_000) + head);
    }
}
