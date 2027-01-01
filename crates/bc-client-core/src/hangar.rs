//! The pilot's hangar as the server tells it (survival rules): where they are, their bay (credits,
//! stores, the suit, the stations' jobs), the exchange, and what they've been told. The server
//! decides everything; this keeps its latest word, and turns what the pilot asks into frames.

use bc_econ::charter::CharterView;
use bc_econ::exchange::Depth;
use bc_econ::wire::{self, HangarView, MarketView, Outcome, Place, Request, Update};
use bc_econ::{Bay, Debrief, Item, Material};
use bc_proto::control::encode_hangar;

#[derive(Clone, Debug, Default)]
pub struct HangarState {
    /// Where the pilot is (`None`: arcade rules, or not told yet).
    pub place: Option<Place>,
    /// Their bay's number.
    pub bay: u8,
    pub view: Option<HangarView>,
    pub market: Option<MarketView>,
    /// The Charter Board (while the pilot is looking at it).
    pub charter: Option<CharterView>,
    /// Into the town by waking there: where they get up, until the town's started there.
    pub wake: Option<bc_econ::wire::Wake>,
    /// The pilot's body (`bc_econ::body`): how fed they are, and for how long.
    pub body: Option<bc_econ::body::BodyView>,
    /// Their fight on foot (`Update::Hurt`, `crate::brawl`): their health, and whether they're down.
    pub hurt: Option<crate::brawl::Hurt>,
    /// The book (and price history) of the item the pilot is watching.
    pub book: Option<(Depth, Vec<u64>)>,
    /// What to tell the pilot (the text, and whether it was done or refused), oldest first. The
    /// UI takes them.
    pub notes: Vec<(String, bool)>,
    /// Sorties that ended, oldest first. The UI takes them.
    pub sorties: Vec<(Outcome, String)>,
    /// Their payout sheets (`bc_econ::debrief`), oldest first: the UI takes them...
    pub debriefs: Vec<Debrief>,
    /// ...and the last one is kept.
    pub last_debrief: Option<Debrief>,
    /// News, oldest first. The UI takes it.
    /// The fare in the pilot's car in the town: the lift whose square they asked for, and their pay.
    pub fare: Option<(u16, u64)>,
    /// Across the hub and down lift `k`'s spoke (`Update::Across`), till the walk takes it.
    pub across: Option<u16>,
    /// The ring's town's people knocked down (or away as fares) round the pilot, as the server last
    /// said (`Update::Street`), and all it said of what's been taken out of the town's crowd there.
    pub street: Vec<bc_econ::wire::Down>,
    pub taken: crate::taken::Said,
    /// How much the Watch wants the pilot, 0 to 5, as the server holds it, and what last raised it
    /// (`Update::Heat`).
    pub heat: u8,
    pub heat_cause: Option<bc_sim::colony::watch::Offence>,
    /// What the Watch made of what the pilot did, oldest first (`Update::Watched`): the offence as
    /// taken, whether anybody saw it, and their level after. The UI takes them.
    pub watched: Vec<(bc_sim::colony::watch::Offence, bool, u8)>,
    /// The incidents the Watch is answering in the town (`Update::Incidents`).
    pub incidents: Vec<bc_econ::wire::Incident>,
    /// The Watch's units near the pilot in the town (`Update::Units`), and how many times they've
    /// been said (`crate::watch::Pursuit` eases them from one word to the next).
    pub units: Vec<bc_econ::wire::Unit>,
    pub units_heard: u64,
    /// The town's people out of its crowd round the pilot (`Update::Crowd`: near, placed further
    /// off, and how many more), and how many times they've been said (`crate::crowd::Loose` eases
    /// them from one word to the next).
    pub crowd: (Vec<bc_econ::wire::Promoted>, Vec<bc_econ::wire::Placed>, u32),
    pub crowd_heard: u64,
    pub news: Vec<String>,
    /// On foot: the names of the people seen there, by the slot the plaza knows them by.
    pub people: std::collections::HashMap<u16, String>,
    /// The colony's radio: who said what, oldest first (any rules). The UI takes it.
    pub said: Vec<(String, String)>,
    /// Sales filled on the Exchange this session (its `SOLD …` notes; `objectives`).
    pub sales: u32,
    /// Fares set down and paid this session (`Update::Fare` with none aboard and a pay;
    /// `objectives`).
    pub fares: u32,
    /// Sorties this session whose sheet paid a bounty (`objectives`).
    pub bounties: u32,
    /// Bumped by every update (the UI redraws when it moves).
    pub version: u64,
}

impl HangarState {
    /// Takes in an update. Whether the pilot just came back from the sector into the hangar: what
    /// they saw is done with.
    pub fn apply(&mut self, update: Update) -> bool {
        self.version += 1;
        match update {
            Update::Place { place, bay, wake } => {
                let back = self.place == Some(Place::Space) && place == Place::Hangar;
                (self.place, self.bay, self.wake) = (Some(place), bay, wake);
                return back;
            }
            Update::Hangar(view) => self.view = Some(view),
            Update::Market(market) => self.market = Some(market),
            Update::Charter(view) => self.charter = Some(view),
            Update::Book { depth, history } => self.book = Some((depth, history)),
            Update::Note { text, ok } => {
                // The Exchange's word of a sale filled (`bc_econ::exchange`).
                if ok && text.starts_with("SOLD ") {
                    self.sales += 1;
                }
                self.notes.push((text, ok));
            }
            Update::Sortie { outcome, text, debrief } => {
                self.sorties.push((outcome, text));
                if let Some(d) = debrief {
                    self.bounties += u32::from(d.lines.iter().any(|l| l.what == "BOUNTIES" && l.cr > 0));
                    self.debriefs.push(d.clone());
                    self.last_debrief = Some(d);
                }
            }
            Update::News { text } => self.news.push(text),
            Update::People { people } => {
                for p in people {
                    self.people.insert(p.id, p.name);
                }
            }
            Update::Said { from, text } => self.said.push((from, text)),
            Update::Body(view) => self.body = Some(view),
            Update::Street { near, districts, lanes } => {
                self.taken.apply(&near, districts, lanes);
                self.street = self.taken.down();
            }
            Update::Fare { to, pay } => {
                if to.is_none() && pay > 0 {
                    self.fares += 1;
                }
                self.fare = to.map(|k| (k, pay));
            }
            Update::Heat { level, cause } => (self.heat, self.heat_cause) = (level, cause),
            Update::Across { to } => self.across = Some(to),
            Update::Watched { what, seen, level } => {
                if self.watched.len() >= 8 {
                    self.watched.remove(0);
                }
                self.watched.push((what, seen, level));
            }
            Update::Incidents { incidents } => self.incidents = incidents,
            Update::Units { units } => {
                self.units = units;
                self.units_heard += 1;
            }
            Update::Crowd { near, mid, far } => {
                self.crowd = (near, mid, far);
                self.crowd_heard += 1;
            }
            Update::Hurt { hp, down_s, by, helper } => {
                let heard = self.hurt.as_ref().map_or(0, |h| h.heard) + 1;
                self.hurt = Some(crate::brawl::Hurt { hp, down_s, by, helper, heard });
            }
        }
        false
    }

    /// How fed the pilot is, once the server has said.
    pub fn fed(&self) -> Option<bc_sim::content::body::Fed> {
        self.body.map(|b| b.fed)
    }

    /// On foot in the hangar bay.
    pub fn in_hangar(&self) -> bool {
        self.place == Some(Place::Hangar)
    }

    /// On foot out on the base's deck, out of the bay's airlock (`docs/RING.md`).
    pub fn in_base(&self) -> bool {
        self.place == Some(Place::Base)
    }

    /// On foot (or driving) in the ring's town, down a spoke's lift (`docs/FREE_ROAM.md`).
    pub fn in_town(&self) -> bool {
        self.place == Some(Place::Town)
    }

    /// Credits, as last told.
    pub fn credits(&self) -> u64 {
        self.view.as_ref().map_or(0, |v| v.credits)
    }

    /// Whether the bay's suit (standing in it, or out) has every weapon its frame carries fitted:
    /// the worn Argo an Arrival is handed hasn't its beam rifle.
    pub fn armed(&self) -> bool {
        match self.view.as_ref().map(|v| &v.bay) {
            Some(Bay::Docked { suit } | Bay::Out { suit }) => {
                (0..3).all(|m| suit.weapon_on(m).is_none() || suit.mounts[m])
            }
            _ => false,
        }
    }

    /// Whether a suit stands in the bay without one of them.
    pub fn unarmed(&self) -> bool {
        !self.armed() && self.view.as_ref().is_some_and(|v| matches!(v.bay, Bay::Docked { .. }))
    }

    /// Whether a suit stands in the bay as it launched, nothing for the crew to mend.
    pub fn sound(&self) -> bool {
        self.view.as_ref().is_some_and(|v| matches!(v.bay, Bay::Docked { .. }) && v.mend == 0)
    }

    /// The pilot's standing with the colony, as the Charter Board last told it.
    pub fn standing(&self) -> u64 {
        self.charter.as_ref().map_or(0, |c| c.standing)
    }

    /// The Almagest's aces the pilot has downed, as the Charter Board last told it.
    pub fn aces_downed(&self) -> u32 {
        self.charter.as_ref().map_or(0, |c| c.mine_aces)
    }

    /// Whether the pilot has siderium in their stores, or a job making it.
    pub fn smelting(&self) -> bool {
        let siderium = Item::Material(Material::Siderium);
        self.view.as_ref().is_some_and(|v| {
            v.stock.iter().any(|&(item, q)| item == siderium && q > 0)
                || v.jobs.iter().any(|j| j.item == siderium)
        })
    }
}

/// A request as a control-stream frame.
pub fn frame(req: &Request) -> Vec<u8> {
    let json = wire::encode(req);
    let mut out = vec![0u8; json.len() + 3];
    let n = encode_hangar(&json, &mut out).unwrap_or(0);
    out.truncate(n);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bc_proto::control::Frame;

    #[test]
    fn requests_frame_and_updates_land() {
        let bytes = frame(&Request::Launch);
        let Ok(Some((Frame::Hangar(p), used))) = Frame::decode(&bytes) else { panic!() };
        assert_eq!(used, bytes.len());
        assert_eq!(wire::decode::<Request>(p), Some(Request::Launch));

        let mut h = HangarState::default();
        let place = |place| Update::Place { place, bay: 7, wake: None };
        assert!(!h.apply(place(Place::Hangar)));
        assert!(h.in_hangar());
        assert!(!h.apply(place(Place::Space)));
        assert!(h.apply(place(Place::Hangar)), "back from the sector");
        assert!(!h.apply(place(Place::Town)));
        assert!(h.in_town());
        assert!(!h.apply(place(Place::Hangar)), "up from the town");
        assert!(!h.apply(place(Place::Base)));
        h.apply(Update::Note { text: "MADE 80 kg STEEL".into(), ok: true });
        assert_eq!(h.notes.len(), 1);
        assert_eq!(h.version, 7);
        // The body, once the server has said.
        assert_eq!(h.fed(), None);
        let peckish = bc_sim::content::body::Fed::Peckish;
        h.apply(Update::Body(bc_econ::body::BodyView { fed: peckish, food_s: 2_400, well_fed_s: 0 }));
        assert_eq!(h.fed(), Some(peckish));
        assert_eq!(h.body.map(|b| b.food_s), Some(2_400));
    }

    /// What the objectives read off the server's word: a suit armed, standing, aces
    /// downed, siderium.
    #[test]
    fn the_objectives_read_the_servers_word() {
        let mut h = HangarState::default();
        assert!(!h.armed() && !h.unarmed() && !h.smelting(), "nothing told yet");
        assert_eq!((h.standing(), h.aces_downed()), (0, 0));
        // The worn Argo an Arrival is handed hasn't its beam rifle; a complete one, docked or out, is
        // armed.
        let starter = bc_econ::Hangar::starter();
        h.apply(Update::Hangar(HangarView::of(&starter, 0)));
        assert!(!h.armed() && h.unarmed(), "the starter's Argo came without its rifle");
        let argo = bc_econ::Suit::complete(bc_proto::FrameId::Argo);
        let mut whole = bc_econ::Hangar { bay: Bay::Docked { suit: argo.clone() }, ..starter.clone() };
        h.apply(Update::Hangar(HangarView::of(&whole, 0)));
        assert!(h.armed());
        whole.bay = Bay::Out { suit: argo };
        h.apply(Update::Hangar(HangarView::of(&whole, 0)));
        assert!(h.armed(), "out on a sortie, as fitted");
        whole.bay = Bay::Empty;
        h.apply(Update::Hangar(HangarView::of(&whole, 0)));
        assert!(!h.armed() && !h.unarmed(), "no suit in the bay");
        // The Charter Board's word.
        let mut charter = bc_econ::Board::new().view("a", 0);
        charter.standing = 120;
        charter.mine_aces = 2;
        h.apply(Update::Charter(charter));
        assert_eq!((h.standing(), h.aces_downed()), (120, 2));
        // Siderium: a job making it, or some in the stores.
        let siderium = Item::Material(Material::Siderium);
        let mut view = HangarView::of(&starter, 0);
        view.jobs.push(wire::JobView {
            station: bc_econ::Station::Foundry,
            item: siderium,
            batches: 1,
            done: 0,
            secs: 600,
            secs_left: 600,
        });
        h.apply(Update::Hangar(view));
        assert!(h.smelting(), "queued at the foundry");
        let mut view = HangarView::of(&starter, 0);
        view.jobs.push(wire::JobView {
            station: bc_econ::Station::Fabricator,
            item: Item::Material(Material::Steel),
            batches: 1,
            done: 0,
            secs: 60,
            secs_left: 60,
        });
        h.apply(Update::Hangar(view.clone()));
        assert!(!h.smelting(), "steel's no siderium");
        view.stock.push((siderium, 0));
        h.apply(Update::Hangar(view.clone()));
        assert!(!h.smelting(), "none of it");
        view.stock.push((siderium, 4));
        h.apply(Update::Hangar(view));
        assert!(h.smelting(), "in the stores");
    }
}
