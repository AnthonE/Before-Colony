# Before Colony · NOW.md — what next

The backlog, by lane: what a builder can pick up, what the house is building this round, and what
waits on the owner. An item says what's left and where to start, not how it got here; the story is
in git and the area docs. Brought up to date 2026-12-29, when the owner chose the focus: **the first
hour, end to end**. One path, polished: wake in the town, take a car, carry a fare, ride up to the bay,
launch, kill a drone, come home and get paid (`DECISIONS.md`). What doesn't serve it is parked.

- **Labels are stable.** Code, commits and pull requests cite `NOW.md §<label>`. A label never
  moves to other work; a closed one is listed under §Labels.
- **Done work is deleted, not ticked.** A pull request names the label it closes on its first
  line; the house deletes the item when it merges (`CLAUDE.md`: outside work doesn't edit `docs/`).
- **The area doc wins on conflict.** An item points into its area's doc and doesn't restate it.
  Where they disagree, the area doc is right and this file is stale: say so in the PR.
- **A new label** appears only where an area doc has none of its own. The area docs' labels are
  reused as they are: `fr-` for `FREE_ROAM.md`'s phases, `ring-` for `RING.md`'s, `oc-` for
  `OPEN_CITY.md`'s, `peers-` for `PEERS.md`'s numbered list.

Each item has a machine check and a look check (`PHASES.md`, "How we build it"); it's done when
both pass. **Wire: yes** means the change moves the wire. An incompatible change (an encoding in
`crates/bc-proto`, the Welcome, a message an older client would misread) bumps `PROTOCOL_VERSION`
in `crates/bc-proto/src/lib.rs` in the same PR, and the handshake then refuses older clients;
additive JSON an older page ignores (a new `Request` or `Update` in `crates/bc-econ/src/wire.rs`)
needs none (`OPEN_CITY.md`, "On the wire"). New variants go at the end of their enums by
convention, so parallel branches merge cleanly: the JSON is tagged, so their order isn't on the
wire. `scripts/quick.sh` is the floor for every item; `CONTRIBUTING.md` has the check for each
kind of change.

---

# In flight (house) — not offered this round

Built now by the house's own sessions, each on its own branch. A pull request that does one of these is
closed as a duplicate; build beside it, not on it.

## e2e-red · The red nightly suites *(e2e lane · house)*

The nightly browser suites (`.github/workflows/e2e.yml`) haven't had a green run since 2026-10-15. On
2026-12-29's, `hangar`, `frames` and `report` failed; all three pass in the dev container, so it looks like
the runner's slower renderer timing out. `base` had never run nightly, and does now. 0.2's exit bar wants them green
seven nights running.

---

# Buildable now — 0.2 · The First Hour

`PHASES.md`, 0.2: a new pilot's first hour as good as anything in the genre. Only this is being built.

The first five (`fh-`) came from playing the path end to end on 2026-12-29, in the order they block it.

## fh-drone · A first drone a new pilot can kill *(sim + econ lane)*

- **Read first:** `DESIGN.md`, "Objectives and the chart"; `crates/bc-econ/src/hangar.rs` (`worn_argo`).
- **Left:** the starter Argo goes out with no beam rifle, armour at 55 to 70% and tired radiators, against
  the whole patrol. Eight of our own pilots (`bc-bot`'s `drone`) flown in it against 24 drones lost all 9
  sorties, 61 to 95 s after launch, with no kills. Give the first sortie a fight it can win: one drone,
  alone, near the dock, and a suit fit to meet it.
- **Machine check:** a test that the kit-aware pilot in the starter suit downs the first drone and gets home
  most of the time, over a run of seeds.
- **Look check:** `scripts/pt`, launch to a kill to the bay, flown by hand.
- **Wire:** no.

## fh-path · The objectives in the order of the hour *(client lane)*

- **Read first:** `crates/bc-client-core/src/objectives.rs` (`SURVIVAL`).
- **Left:** after GO UP TO YOUR SUIT the list turns to standing, Fornax, hiding, mining, selling and arming;
  DOWN A DRONE is eleventh of fifteen. The hour is: a car, a fare, up to the suit, launch, down a drone,
  come home and get paid. The rest after it.
- **Machine check:** `scripts/quick.sh bc-client-core`; `scripts/e2e.sh hangar webgl2`.
- **Look check:** the path played from waking to paid (`scripts/pt`), each objective leading to the next.
- **Wire:** no.

## fh-fare · Somebody visibly waiting for a ride *(client lane)*

- **Read first:** `crates/bc-client-core/src/town.rs` (`fare_at_hand`, `radar`).
- **Left:** a fare looks like anyone standing in a square: no mark in the view, none on the radar, and the
  prompt comes only once the car has stopped within 9 m of them. Have them hail, and mark them.
- **Machine check:** `scripts/quick.sh bc-client-core`; `scripts/e2e.sh town webgl2`.
- **Look check:** CARRY A FARE done by hand from the first car, without being told where to look.
- **Wire:** no.

## fh-wake · The first view *(town lane)*

- **Read first:** `RING.md`, "The look"; `crates/bc-sim/src/content/town.rs` (Hub Gate's square).
- **Left:** a new pilot wakes looking over an empty grey square at a building site, the town's life far
  off. The first ten seconds should sell the ring: the floor rising ahead, people, a car at hand.
- **Machine check:** the town's goldens move only with the layout, named in the commit.
- **Look check:** `scripts/pt showcase town` at High from where they wake, beside the references.
- **Wire:** only if the layout moves.

## fh-law · The first thing asked isn't a crime *(town lane)*

- **Read first:** `OPEN_CITY.md`, "Heat and the Watch".
- **Left:** TAKE A CAR, the first objective, is answered by SEEN TAKING A CAR · THE WATCH IS TOLD. Either the
  first car is theirs to take (a pool car by the lift), or the game means it and says so.
- **Machine check:** `scripts/quick.sh bc-server`; a step in `scripts/e2e.sh town webgl2`.
- **Look check:** `scripts/pt`, the first car taken.
- **Wire:** no.

## fr-v1 · The town far round the ring, steady *(client lane)*

- **Read first:** `FREE_ROAM.md` §6 (V).
- **Left:** the town is drawn round the view (`town_mesh::seen_from`), so nothing is far from the origin.
  What's still coarse is the pilot's own place round the ring: an `f32`, 2 mm steps at 18 km from Hub
  Gate. See whether a walk there shimmers; if it does, keep the walker's place from the nearest cell.
- **Machine check:** both wasm clippies (`scripts/quick.sh`); `scripts/e2e.sh town webgl2`.
- **Look check:** a walk and a drive far round the ring beside one at Hub Gate (`scripts/pt`).
- **Wire:** no.

## ring-r4 · The base's buildings, one at a time, the briefing room first *(ring lane)*

- **Read first:** `RING.md`, its status table and "R4 on" in its build order.
- **Left:** every building after Bay Row and the test hall: in order, the briefing room, the
  armoury, the mess, the Proving Ground, the militia's hangar. One building a PR.
- **Start:** `crates/bc-sim/src/content/base.rs` (the prefab, from Gates' pieces:
  `crates/bc-sim/src/pieces`), `crates/bc-client-core/src/muster.rs` and `piece_mesh.rs` (the station
  language), `crates/bc-client/src/base.rs` (drawn in the drum).
- **Machine check:** `scripts/quick.sh bc-sim` (`PIECES_GOLDEN` moves only with the layout, named
  in the commit); a step in `scripts/e2e.sh base webgl2` walking into the building.
- **Look check:** a camera in `?showcase=base` on it, and screenshots in the PR: R4's recipe
  wants them before it merges.
- **Wire:** yes if the building puts a desk on the deck (its terminal's requests), else no.

## peers-p0 · The objective's door marked in the view, on foot *(client lane)*

- **Read first:** `PEERS.md`, "What we take", P0 item 3 (its last line); `UI.md`'s rules.
- **Left:** flying, the objective has a waypoint in the view (◆, held at the edge: `map.rs`); on
  foot only the map marks the door (`bc_client_core::objectives::waypoint_at`). Mark it in the view
  on foot too, in the town and on Bay Row, by the same rules.
- **Machine check:** `scripts/quick.sh bc-client-core`; `scripts/e2e.sh town webgl2`.
- **Look check:** `scripts/pt` on the street with each of the street's objectives (TAKE A CAR,
  CARRY A FARE, GO UP TO YOUR SUIT): `scripts/pt shot` with the marker on its place.
- **Wire:** no.

## perf-ref · 60 fps at High on the reference machine *(client lane)*

- **Read first:** `PHASES.md`, "What AAA means" 2; `DECISIONS.md`, §open (the reference machine:
  Iris Xe graphics in Chrome until the owner names one); `FREE_ROAM.md` §6.
- **Left:** 60 fps at High on the town's crowded camera (`?showcase=town&cam=9&quality=high`) and
  on the launch, on that machine or its like.
- **Machine check:** **numbers from real hardware**: the GPU, the browser and its version, the
  build (WebGL2 or WebGPU), and `?perf=1`'s frame time and counts before and after, in the PR body.
  `scripts/e2e.sh perf webgl2` is a smoke test only: it runs on SwiftShader, which is neither the
  look nor the speed (`CLAUDE.md`'s traps), so its numbers prove nothing about the machine.
- **Look check:** the same camera's screenshot before and after: faster, not plainer.
- **Wire:** no.

## wasm-size · The browser build's size, and a cold start under 30 s *(client lane)*

- **Read first:** `README.md`, "Known limitations"; `PHASES.md` 0.2's exit bar (cold start to the
  street in under 30 s).
- **Left:** trim Bevy's features and run `wasm-opt` (`BC_WEB_OPT=1` in `scripts/build-web.sh`).
  Measure first: the README's figure is from an earlier build.
- **Machine check:** `scripts/build-web.sh webgl2` and `scripts/build-web.sh webgpu` sizes, raw and
  brotli, before and after in the PR; `scripts/e2e.sh gfx webgl2` still clean.
- **Look check:** a cold start timed on a named machine and link, title to the street.
- **Wire:** no.

## webgpu · The WebGPU build on real hardware *(client lane)*

- **Read first:** `README.md`, "Known limitations"; `CLAUDE.md`, rule 6 (derivatives at the top
  of `fragment()`).
- **Left:** the WebGPU build compiles and has never been seen working: the sandbox's software
  WebGPU loses its device. Run it on a real GPU, fix what breaks, name the device.
- **Machine check:** `scripts/quick.sh` (its WebGPU clippy); `scripts/build-web.sh webgpu`.
- **Look check:** the showcase's scenes on WebGPU beside WebGL2, the GPU and browser named.
- **Wire:** no.

## browsers · Firefox and Safari *(client lane)*

- **Read first:** `README.md`, "Quick start" (its last paragraph).
- **Left:** only Chromium has been tested. Firefox and Safari 26.4+ ship WebTransport; the dev
  server's self-signed certificate rides `serverCertificateHashes`, which may not work there.
- **Machine check:** what's fixed passes `scripts/quick.sh`; a Playwright project for the browser
  if it can run headless.
- **Look check:** title to the street and a launch, on a named browser and OS.
- **Wire:** no.

## ui-next · What `UI.md`'s "Next" lists *(page lane)*

- **Read first:** `UI.md`, its rules and "Next".
- **Left:** the HUD's scale and opacity as settings (`crates/bc-client-core/src/settings.rs`'s
  `KNOBS`); the Orrery's panel as instruments; at the suit's console, the chosen slot's part lit on
  the suit itself (its paint is house work: §livery); the objective's marker in the view kept clear
  of the focus tags. One a PR.
- **Machine check:** `scripts/build-web.sh page`, `scripts/e2e.sh gallery`, and
  `scripts/quick.sh bc-client-core` (`page_contract.rs` reads `web/ui.js` against the page's types).
- **Look check:** the gallery's shots of the screens it touched, before and after.
- **Wire:** no.

## launch-clock · The launch shot's lurch *(client lane)*

- **Read first:** `ROADMAP.md`, "The loop's loose ends", its "Next".
- **Left:** on the throw out of the bay door the ring is drawn on the view clock and the own suit
  on the input clock, which can show as a lurch of a door's width if the release lands after the
  cut (`crates/bc-client/src/launch_shot.rs`). See it first; then draw the colony on the own clock
  during the shot.
- **Machine check:** both wasm clippies; `scripts/e2e.sh hangar webgl2`.
- **Look check:** the launch filmed before and after (`scripts/pt`).
- **Wire:** no.

## sec-token · A resume token a `Debug` would print *(proto lane)*

- **Read first:** `SECURITY.md`, promise 4; `crates/bc-proto/src/auth.rs` (a signature's `Debug`
  hides its bytes).
- **Left:** `bc_proto::ControlMsg` derives `Debug`, so a `{:?}` of a `Hello` or a `Token` would
  print a resume token. Nothing logs one today; give the token the signature's treatment so
  nothing can.
- **Machine check:** a case in `crates/bc-proto/tests/secrets.rs`; `scripts/quick.sh bc-proto`,
  its encodings unmoved.
- **Look check:** none: it prints nothing new.
- **Wire:** no.

---

# Parked — 0.3 on, pointers only

Not offered, and not being built: they wait on the first hour (the owner, 2026-12-29: "crews, homes,
businesses and new contracts wait"). Each item's full text as it stood is in git
(`git show 771ee68:docs/NOW.md`). Ask in a draft PR before starting one.

| Label | What | Its doc |
|---|---|---|
| peers-6 | Contracts beyond supply and patrols: haul, clear a claim, escort, recover a wreck | `PEERS.md` 6 |
| peers-8 | Drone offensives and a carrier | `PEERS.md` 8 |
| peers-9 | Agents as population: flaneurs, tugs, haulers and miners in the lanes | `PEERS.md` 9 |
| peers-28 | Crews: gunner seats, a crew's hangar and stores | `PEERS.md` 28 |
| oc-c1 | Cars you own | `OPEN_CITY.md` C1 |
| oc-h | Homes in the town's buildings (the old city's are gone and paid back) | `OPEN_CITY.md` H0–H3 |
| oc-b1 | Businesses: shopfronts leased | `OPEN_CITY.md` B1 |
| oc-x2 | Incidents the whole town reacts to, and on the map | `OPEN_CITY.md` X2 |
| fr-w1 | The Watch's patrols | `FREE_ROAM.md` §4 |
| aquila-anim | Altair's change into Aquila, animated | `PHASES.md`, the Look track |
| fr-d1 | The town split into district sectors | `FREE_ROAM.md` D1, `SCALE.md` D |
| store-db | Pilots and stores in a database, with backups | `PHASES.md` 0.4 |

---

# OP · the owner's lane — no builder can pick these

- **The board's price** and posting the `before-colony-pr` lane on elopros.com (`DECISIONS.md`,
  §open; `CONTRIBUTING.md`), with the store's listing spelling the repo as GitHub does,
  AnthonE/Before-Colony: a delivery's link is checked against it letter for letter.
- **The security bounty:** its award per severity, and turning on GitHub's private vulnerability
  reporting for the repo (`SECURITY.md`).
- **The repo's settings:** Actions approval for first-time contributors, and the CI checks required
  on `main`.
- **The knobs still open** (`DECISIONS.md`): the reference machine, the PvP range, what a kill
  outside it owes, the voice's ranges.
- **Sign-offs on the look and the feel**, on a real GPU, once a phase at least (`PHASES.md`).
- **Publishing the page and deploying** (`CLAUDE.md`, operator-only).
- **Merging**, which on the board is the act that pays (`AGENTS.md`, "The deal").

---

# Labels

Every label above is used once (`scripts/refs.sh` checks it). Closed labels, with the commit that
closed them:

| Label | Closed by |
|---|---|
| pvp-range, foot-pvp, voice, rep, snd-foot, elo, livery, wt-pin | 771ee68 (#77), 2026-11-24 |
| ring-r15 (the cylinder's inside cleared, its homes refunded) | 7f61dce and 6a35e9b, 2026-12-29 |
