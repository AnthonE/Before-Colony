//! The colony as the people inside it know it, in closed forms everyone evaluates alike: its day
//! (`time`: the louvres open and close on the tick's clock), its louvres (`louvres`), the docking
//! hub's structures (`hub`: the drum, the bays, the spine and the spokes), the decks people walk
//! (`deck`: the ring's floor and the base's, with the buildings standing on them), the ring's town
//! (`town`: its districts, streets, blocks and buildings, `docs/FREE_ROAM.md`) and its street life
//! (`street`: its traffic and its people on foot, on the tick's clock).
//! Round it all, its reach (`reach`): where pilots' weapons are safe on one another, and the law
//! that says who harms whom.
//!
//! To suits and shots the colony is `world`'s solid ring and the hub's landmark; this is the rest of
//! it. Like
//! the bodies, nothing here allocates or reads a clock of its own, and every function is the same
//! to the bit on the server and in the browser (libm through `math`).

pub mod brawl;
pub mod census;
pub mod crowd;
pub mod deck;
pub mod hub;
pub mod louvres;
pub mod reach;
pub mod roads;
pub mod square;
pub mod street;
pub mod time;
pub mod town;
pub mod watch;
