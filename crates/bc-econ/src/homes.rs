//! What the colony owes for its homes. The retired cylinder's flats and houses (rented or bought,
//! furnished, their chests filled) went with it (`docs/RING.md`): everything a pilot put into one is
//! paid back in full, once, from the register as it was last saved: a home's price, the rent its panel
//! still held, its furniture's price, and whatever its chests and safes had in them. It waits for
//! each pilot in their bay ([`Homes::collect`]).
//!
//! [`Homes`] reads the old register's file and writes the same shape back with no homes in it, so
//! the settling is done once whatever happens to the server after it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::exchange::{Account, Trader};
use crate::hangar::Hangar;
use crate::item::{Item, thousands};

/// What a piece of furniture sold for, by its slug, cr.
const FURNITURE: [(&str, u64); 14] = [
    ("bed", 900),
    ("sofa", 700),
    ("armchair", 300),
    ("table", 350),
    ("chair", 80),
    ("kitchen", 1_200),
    ("wardrobe", 450),
    ("chest", 250),
    ("safe", 2_500),
    ("lamp", 120),
    ("screen", 600),
    ("plant", 60),
    ("rug", 200),
    ("suit_model", 1_500),
];

/// How a home was held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Tenure {
    /// Rented: what its panel still held to pay the rent with, cr.
    Lease { bank: u64 },
    /// Bought, for `paid` cr.
    Deed { paid: u64 },
}

/// A piece of furniture: which (its slug), and what it held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Piece {
    kind: String,
    #[serde(default)]
    holds: Vec<(Item, u64)>,
}

/// A home someone held, as much of it as is owed for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Held {
    holder: Trader,
    tenure: Tenure,
    #[serde(default)]
    pieces: Vec<Piece>,
}

/// The register: the homes not settled yet, and what waits for pilots in their bays.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Homes {
    #[serde(default)]
    held: BTreeMap<u32, Held>,
    #[serde(default)]
    accounts: BTreeMap<Trader, Account>,
}

impl Homes {
    /// Settles every home still on the register onto its holder's account. How many there were.
    pub fn settle(&mut self) -> usize {
        let held = std::mem::take(&mut self.held);
        let n = held.len();
        for h in held.into_values() {
            let mut credits = match h.tenure {
                Tenure::Lease { bank } => bank,
                Tenure::Deed { paid } => paid,
            };
            let a = self.accounts.entry(h.holder).or_default();
            for p in h.pieces {
                credits += FURNITURE.iter().find(|(slug, _)| *slug == p.kind).map_or(0, |(_, price)| *price);
                for (item, qty) in p.holds {
                    *a.goods.entry(item).or_default() += qty;
                }
            }
            a.credits += credits;
            a.notes.push("YOUR HOME IN THE OLD CYLINDER IS CLOSED: ALL YOU PUT INTO IT IS PAID BACK".into());
        }
        n
    }

    /// Whether anything's waiting for `who` in their bay.
    pub fn owed(&self, who: &str) -> bool {
        self.accounts.contains_key(who)
    }

    /// How many pilots have something waiting.
    pub fn waiting(&self) -> usize {
        self.accounts.len()
    }

    /// What's waiting for `who`, into their hangar, and the news of it.
    pub fn collect(&mut self, hangar: &mut Hangar, who: &str) -> Vec<String> {
        let Some(a) = self.accounts.remove(who) else { return Vec::new() };
        hangar.credits += a.credits;
        for (item, qty) in a.goods {
            hangar.stores.add(item, qty);
        }
        let mut notes = a.notes;
        if a.credits > 0 {
            notes.push(format!("{} CR FROM THE COLONY'S REGISTER OF HOMES", thousands(a.credits)));
        }
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::Ore;

    /// The register as the last build with homes in it saved it: a flat rented and furnished, a house
    /// bought by the same pilot, another's flat, and rent already waiting from one that lapsed.
    const SAVED: &str = r#"{"held":{
        "1301":{"holder":"0xada","name":"Ada","tenure":{"Lease":{"bank":420,"charged_to":1790000000,"unpaid_since":null}},
            "lock":{"code":1234,"guest_code":null,"locked":true,"crew":["0xada"],"guests":[],"misses":0,"last_miss":0,"shut_until":0},
            "open":false,"since":1789000000,"next_piece":3,
            "pieces":[{"id":0,"kind":"bed","s":10,"x":12,"turn":0,"storey":0},
                      {"id":1,"kind":"chest","s":30,"x":12,"turn":1,"storey":0,"holds":[["ore.titanium",250]]}],
            "asleep":[{"piece":0,"who":"0xada","name":"Ada"}]},
        "77":{"holder":"0xada","name":"Ada","tenure":{"Deed":{"paid":96000,"seen":1790000000}},
            "lock":{"code":null,"guest_code":null,"locked":true,"crew":["0xada"],"guests":[],"misses":0,"last_miss":0,"shut_until":0},
            "open":true,"since":1789000000},
        "90":{"holder":"0xbo","name":"Bo","tenure":{"Lease":{"bank":0,"charged_to":1790000000,"unpaid_since":1790000000}},
            "lock":{"code":null,"guest_code":null,"locked":true,"crew":["0xbo"],"guests":[],"misses":0,"last_miss":0,"shut_until":0},
            "open":false,"since":1789000000}},
        "accounts":{"0xcy":{"credits":55,"goods":{},"notes":["FLAT GB LAPSED"]}},
        "rent_taken":10,"sold_for":96000,"paid_back":0,"furniture_sold":1150,"furniture_back":0}"#;

    #[test]
    fn everything_put_into_a_home_is_paid_back_in_full_and_only_once() {
        let mut reg: Homes = serde_json::from_str(SAVED).expect("the old register reads");
        assert_eq!(reg.settle(), 3);
        // Saved and read again (a restart), nothing's left to settle twice.
        let mut reg: Homes = serde_json::from_slice(&serde_json::to_vec(&reg).unwrap()).unwrap();
        assert_eq!((reg.settle(), reg.waiting()), (0, 3));

        let mut ada = Hangar::starter();
        let (credits, titanium) = (ada.credits, ada.stores.get(Item::Ore(Ore::Titanium)));
        assert!(reg.owed("0xada"));
        let notes = reg.collect(&mut ada, "0xada");
        // The house's price, the flat's rent, a bed and a chest.
        assert_eq!(ada.credits - credits, 96_000 + 420 + 900 + 250);
        assert_eq!(ada.stores.get(Item::Ore(Ore::Titanium)) - titanium, 250);
        assert!(notes.iter().any(|n| n.contains("97,570 CR")), "{notes:?}");
        assert!(!reg.owed("0xada") && reg.collect(&mut ada, "0xada").is_empty(), "once");

        // What was waiting already still is; and a home with nothing left in it says so.
        let mut cy = Hangar::starter();
        let had = cy.credits;
        reg.collect(&mut cy, "0xcy");
        assert_eq!(cy.credits - had, 55);
        assert_eq!(reg.collect(&mut Hangar::starter(), "0xbo").len(), 1);
        assert_eq!(reg.waiting(), 0);
    }
}
