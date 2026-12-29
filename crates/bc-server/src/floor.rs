//! `/floor.json`: who stands on the Colony Exchange's trading floor, for the Elo Pros store's trade
//! page (`docs/FLOOR.md`). The floor was a room of the retired cylinder's city, and the ring's town has
//! its site but not its building yet, so the answer is that it's closed: the store's page reads that
//! and shows its own terminal instead.

use crate::pilots::unix_now;

/// The whole document while there's no floor: `{at, open: false}`.
pub fn json() -> serde_json::Value {
    serde_json::json!({ "at": unix_now(), "open": false })
}
