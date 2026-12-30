# The Exchange floor, from the store

The Colony Exchange's trading floor was a room of the retired cylinder's city, where pilots and the Elo Pros
store's signed-in traders stood together: walked into in the game, and framed on the store's trade page
(`?showcase=floor`). It was deleted with that city on 2026-12-29; its design and code are in git
(`git show 771ee68:docs/FLOOR.md`).

**What's left:** the store's page still reads `/floor.json` (`crates/bc-server/src/floor.rs`), which answers
`{"at", "open": false}` with nobody on it, and `?showcase=floor` falls back to the line-up. The avatars' models
(`web/assets/avatars/`) are kept and no longer shipped.

**If it comes back,** it's a hall in the ring's town, on its site on Charter Square (`content::town::PLACES`).
The rule it was built by stands: one room, two clients. There's never a second copy of the floor to keep in
step, and it never shows anyone who isn't there.
