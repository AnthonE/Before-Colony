# Security and cheating

Before Colony's server runs the world and a client only asks it things. These are its promises,
each with the code that keeps it and the test that proves it. Breaking one, privately reported, is
a paid finding (below).

## The promises

1. **The server decides.** A client sends inputs (`bc_proto::InputCmd`) and, on foot, poses; flight,
   combat, damage, the hangar, the fabricator, the Exchange and the Charter Board are the server's.
   - A client is told only what its suit's sensors detect (`Sim::detects`; `docs/NETCODE.md`,
     "Trust"), so a hacked client has nothing hidden to draw. The Eclipse and the hide spots hold:
     `crates/bc-sim/tests/concealment.rs`.
   - A shot looks back at most 8 ticks, 267 ms (`MAX_REWIND_TICKS` in
     `crates/bc-sim/src/config.rs`): `crates/bc-sim/tests/lagcomp.rs`, `rewind_is_clamped`.
   - On foot the server passes on only a pose that could happen, on Bay Row and in the ring's town alike
     (`crates/bc-server/src/plaza.rs`): no teleport, no wall, no other floor, a car's pace only at the
     wheel. The plaza's own tests refuse each (`cargo test -p bc-server --release --lib plaza`):
     `a_teleport_a_wall_or_another_floor_isnt_passed_on`,
     `out_on_bay_row_pilots_walk_the_base_deck_and_see_only_each_other` and
     `down_in_the_town_pilots_walk_and_drive_round_the_ring_and_see_each_other_across_its_seam`.
     The other way round, a real walk is never refused: `crates/bc-server/tests/foot_plausible.rs`.
   - Signing in proves the wallet: the server rebuilds the message the wallet signed and checks
     the signature, or the Elo Pros pass (`crates/bc-auth`): `crates/bc-server/tests/login.rs`.
   - The side a pilot flies for is the server's: `crates/bc-server/tests/sides.rs`.
   - Connections, sign-ins and every client's rates are capped (`docs/ARCHITECTURE.md`, "Under
     abuse"): `crates/bc-server/tests/admit.rs`.
2. **No client can make the tick allocate, lock or wait.** The sector's storage is sized when it's
   built and its queues are bounded: `crates/bc-sim/tests/no_alloc.rs` and
   `crates/bc-sector/tests/no_alloc_sector.rs` count heap operations and hold them at 0, and a
   live server reports its own on `/status` (`hot_path_allocations`).
3. **Suits are safe from each other within the colony's reach.** Pilots in suits can't harm each other
   within 5 km of the ring's hull and the hub (`docs/DECISIONS.md`; `bc_sim::colony::reach`), and the
   colony itself never takes fire. Past it, with the server's `--pvp`, any side harms any other:
   `crates/bc-server/tests/open_space.rs`. No suit flies inside the colony at all. **On foot it is open
   season anywhere** (the owner's decision, `docs/DECISIONS.md`, 2026-11-23): pilots on foot hurting each
   other is the game, and the Watch answers it.
4. **Signatures and resume tokens are never logged.** A signature's `Debug` names its length and
   never its bytes, and so does any message carrying one (`crates/bc-proto/src/auth.rs`:
   `crates/bc-proto/tests/secrets.rs`); a wallet in a log is shortened (`pilots::short`); an
   agent's key file is readable by its owner only (`bc_bot::key`). Resume tokens are kept out of
   logs by review today: `docs/NOW.md` §sec-token gives them a signature's `Debug`.
5. **Voice is never stored or logged.** The server passes a pilot's voice to those in range
   (`crates/bc-server/src/voice.rs`) and keeps none of it: not on disk, not in a log, not in a report.
   `crates/bc-server/tests/voice.rs`.

Aimbots and aim assistance are not here: the lock-on already moves a suit about its target by
design (`docs/LOCK.md`), and an input a person could have sent is legal.

## Paid findings

One award per underlying finding, to its first valid report.

| severity | what |
|---|---|
| **Critical** | playing as a wallet you don't hold, or a forged pass taken; credits, items or standing minted, or taken from another pilot's hangar; a client learning what its suit's sensors don't detect, through the real client path |
| **High** | breaking the server's authority (speed, rate of fire, damage, a craft or trade the rules refuse); a hit from further back than the rewind's bound; an on-foot pose the plaza should refuse; a suit harming a pilot within the colony's reach, or the colony taking fire; a signature or resume token written to a log; voice stored or logged |
| **Medium** | one client's crafted traffic (not volume) crashing or stalling a sector or the server for everyone on it, or making the tick allocate |

**The award for each severity is posted on Before Colony's board**
(<https://elopros.com/games/before-colony/board/>) by the owner; this file never types a figure.
Until one is posted there is no security bounty: a finding is still welcome and credited, and
nothing is owed.

## How to report

Privately, through GitHub's private vulnerability reporting: the repository's **Security** tab,
**Report a vulnerability**. Never in a public issue, pull request, comment or test name.

The owner has to turn that reporting on for the repository (Settings, Code security). Until the
Security tab offers it, open a public issue titled "security contact" that says nothing about the
finding, and the owner will open a private channel.

A good report names the commit, the steps and the evidence: best of all, a failing test in the
shape of the promise's own (above), or a `bc-bot` agent that does it (`crates/bc-bot`). If an agent
helped, name the exact harness, provider and model.

## Rules for testing

- Test against your own server: `cargo run -p bc-server --release`, with your own clients and
  agents (`crates/bc-bot`).
- Never against a server with other people on it, and never volume.
- No one else's wallet, account or data.
- **Out of scope:** volumetric denial of service (floods are for the network in front of the
  server: `docs/ARCHITECTURE.md`, "Under abuse"); the development HTTP server's routes (`/status`,
  `/floor.json` and the rest: deployed, they sit behind a proxy); elopros.com and the services we
  call; social engineering; aimbots; and what the design allows (pilots on foot fighting anywhere,
  the Watch's answer to it).

We fix first and disclose after, with credit if you want it.
