# Before Colony: architecture

```
 browser (Bevy 0.19 → wasm32)                          server (Rust, one process)
┌──────────────────────────────┐   WebTransport   ┌────────────────────────────────────────────────┐
│ bc-client  (render, HUD, FX) │  (HTTP/3, QUIC)  │ tokio (2 workers)                               │
│   └ bc-client-core           │ ── datagrams ──▶ │  session tasks ──rtrb SPSC per slot──┐          │
│       prediction (bc-sim)    │ ◀─ datagrams ─── │  control stream   ArrayQueue control │          │
│       interpolation, world   │ ── control ────▶ │  oracle worker ◀─rtrb─┐              ▼          │
└──────────────────────────────┘    stream        │                       │   ┌──────────────────┐ │
 agents: bc-bot (native, wtransport)              │  axum dev HTTP        └── │ sector-0 thread  │ │
   └ bc-client-core (same code path)              │  (/, /cert-hash,          │  bc-sector       │ │
                                                  │   /status)                │   └ bc-sim tick  │ │
                                                  │                           └──────┬───────────┘ │
                                                  │  egress-0 thread ◀─rtrb bytes────┘ unpark()    │
                                                  │   send_datagram                                │
                                                  └────────────────────────────────────────────────┘
```

## Crates

| Crate | Kind | Role |
|---|---|---|
| `bc-proto` | `no_std`, **no `alloc`** | Wire format: bit packing, quantization, input/snapshot/event/control codecs. It *cannot* allocate. |
| `bc-sim` | `no_std` + `alloc` at construction only | The simulation: flight, weapons, damage (and the systems inside the parts), lag comp, sensors, drone AI, the Orrery, the debris field, salvage and mining; the bodies suits stand on (`bodies`, `content::landmarks`), surface contact (`ground::move_step`), a body on foot (`foot`), the town's cars (`car`), and concealment. Each suit's stat sheet (`tuning`): its frame times what's broken and what's fitted, built the same way by the server and the owner's prediction. The First Colony as closed forms (`colony`): its decks (`colony::deck`), its day on the tick's clock, the ring's hub and louvres (`colony::hub`, `colony::louvres`), and the town's streets, blocks, buildings, traffic and people worked out from where you ask (`colony::town`, `colony::street`, its tables in `content::town`). Shared by the server and the browser. |
| `bc-sector` | std, no tokio | The hot loop: a paced thread, lock-free queues, jitter buffers, interest, snapshot encoding, metrics. |
| `bc-orrery` | std + tokio | Tactical oracles off the hot path: the `TacticalOracle` trait, `JevOracle`, the worker. |
| `bc-client-core` | std, no transport | Client state machine for the browser *and* bots: clock, inputs, prediction, interpolation, world model, the salvage view, `DroneBrain`, `MinerBrain` and `LanderBrain`; the sector's bodies as the client knows them (`surface`), the camera's clamp to them, a walking suit's gait (`gait`) and the landmarks' meshes (`body_mesh`); the link state machine (dial, sign in, redial), the pointer, settings, first-flight hints, the objectives and their waypoints (`objectives`), the HUD's and page's palette; survival: the hangar as the server tells it (`hangar`), the bay's layout (`bay`) and the first-person walker's guide (`walker`; the body is `bc_sim::foot`'s). The ring's town and the base on foot: the town's meshes by distance (`town_mesh`), its people and cars drawn (`life`, `life_mesh`), driving (`vehicle`), the Watch and the street's crimes as the pilot sees them (`watch`, `holdup`, `brawl`), the base's pieces (`piece_mesh`, `muster`). |
| `bc-econ` | std | The economy, off the hot path: items (ores, materials, each line's parts, weapons, equipment), what's broken inside a suit's parts and what overhauling it takes (`faults`), recipes and the colony's valuations (`catalogue`), stores, the suit in the bay and what it launches as (`suit`), what its life has done to its paint (`weathering`), how its pilot painted it and what that costs (`livery`), the fabricator's and foundry's job queues on the wall clock (`fab`), the Colony Exchange's order books with the colony as a market maker (`exchange`), a pilot's hangar and every request it takes (`hangar`), what's owed for the old city's homes (`homes`), and the JSON messages (`wire`). |
| `bc-auth` | `no_std` | Wallet sign-in: the EIP-4361 message both sides build, EIP-55 addresses, and (features) the server's signature check and a local wallet for agents and tests. The browser builds only the message. |
| `bc-sound` | lib | The sound bank, generated in code (no audio files): cues, the mixer (culling, cooldowns, voices, panning), the cockpit's loops and alarms, the street's on foot (the town's traffic and crowd, a car, the lifts, the bay, the steps), the score (the title theme on the Super Famicom's sound chip, in software). Pure Rust; the browser plays it through Web Audio. |
| `bc-server` | bin + lib | WebTransport sessions (`net/session.rs`: a pilot's session from slot to goodbye, and survival's hangar, sorties and requests), sign-in and the pilot registry (`pilots`: records behind a `PilotStore`, in memory or files, one session per wallet, resume tokens, suits left hidden that are put back at boot), the colony's exchange (`market`), egress thread, roster, dev HTTP, `/status`. |
| `bc-bot` | lib + bins | Bot SDK (`BotClient`), `drone`, `miner`, `flaneur` (on foot in the town) example agents, `bc-swarm` load tester. |
| `bc-client` | wasm32 bin | Bevy app: procedural jointed suits (every frame's kit, animated from its `MeleeSpec`s, walking and kneeling on a body, rolling onto their toes as they push off and tucking them under kneeling, the verniers in their soles firing as they thrust up), sky, colony, field and landmarks (custom shaders), particles and effects (missiles, stream tracers, flame, jammer shimmer; sunlit smoke, burning wrecks, beams that keep a minimum width on screen), the camera's look (a grade on every tier, a lens vignette, a flare that rocks and suits hide), camera (chasing, or from the cockpit: an open canopy and a dash hung on the camera, its screens showing the instruments rendered into one texture by a second UI camera, and a world-aligned radar sphere; `cockpit`), input with lock assist, HUD in the mech monitor style (chamfered plates and hazard-striped cautions from a small UI material, `ui_panel`; amber target corners, off-screen chevrons, a damage silhouette; one set of readings, drawn on the cockpit's dash (`instruments`) or, from outside, round the sight (`sight`); the page's fonts and palette: `bc_client_core::palette`), the Orrery overlay, offline showcase scenes; the hangar bay drawn (`hangar`), with its haze, a flood light's shadow and contact shadows on the deck (`shade`), on foot in it with the launch and homecoming sequences (`onfoot`), and its terminals' data for the page (`terminal`). The colony from outside (`colony`: the ring, its hub, spokes and louvres, and its lights, `dots`) and inside (`city`: the city on a render layer of its own, streamed by level of detail round a floating origin, lit strip by strip, its haze and its windows), and the cap lift and the city on foot (`onfoot`). |
| `bc-model` | lib | The suits' procedural designs on a shared 26-bone rig in anime mecha's proportions (a small head, a short torso over hips 1.55 m above the origin, the knee three-fifths of the way down, long shins and tall feet, the toes hinged across each foot's ball; the sim's humanoid capsules follow it), from a kit of chamfered blocks, turned shapes and lofts through rounded sections (`kit`), the Lodestars' feet one shared design (`frames::foot`: heel, instep and ankle guards, a toe cap on its own bone, a sole split at the hinge with pads and a vernier in each half), and the sockets their kits are drawn from (muzzles, blades, the Talon, missile hatches, the cockpit's eye, the soles' verniers), checked against each frame's hit capsules; a suit put together from several frames' sections (`Parts`, `build_parts`: one frame's head, another's body, arms, legs, backpack or weapon, each with its sockets, a swapped head set where the body's own sat); running lights (`Paint::Light`: port red, starboard green, white strobes, a red beacon, lamps, which the hull shader blinks) and stencils (a unit number in seven-segment digits whose segments the shader lights by each suit's seed, so one mesh carries every suit's number); the legs' two-bone IK (`ik`); ambient occlusion baked into every vertex from the whole suit at rest (`ao`); the cockpit seen from the seat (`cockpit`: the shell, its monitors' faces and their regions of the shared screen texture, the radar's place). A suit faces +z with y up, so its right is -x; designs are drawn with x to the right and mirrored once, as a model is built (`rig::mirror`) |
| `bc-alloc` | lib | Counting global allocator: proves the tick never allocates and counts violations in production. |

## The hot path: no locks, no allocations

"Hot path" means the sector tick: draining inputs, the simulation step, and encoding snapshots for
every client. The rules, and how they are enforced:

| Rule | Enforcement |
|---|---|
| No heap allocation after construction | `bc-sim` storage is `Box<[T]>` sized in `Sim::new`, and `storage.rs` is the only file allowed to allocate. The `no_alloc` tests (`bc-sim`, `bc-sector`) wrap 1,000+ ticks of 64 pilots and 256 drones in `bc_alloc::count` and assert **0** heap operations. |
| No locks | `bc-proto` and `bc-sim` are `no_std`, where `Mutex` does not exist. `bc-sector`'s `clippy.toml` bans Mutex, RwLock, Condvar, mpsc, Rc, String, HashMap, VecDeque, `Vec::push`, `Box::new`, `vec!`, `format!` and `println!`, as a hard error under `-D warnings`. |
| In production too | The server binary installs `CountingAlloc` and marks every tick as a hot region; `/status` reports `hot_path_allocations`. It stayed at **0** in a 64-bot, 256-drone swarm. |
| Cross-thread traffic only through preallocated lock-free queues | An `rtrb` SPSC input ring per client slot, whose producer is carried by a `SlotLease`. A crossbeam `ArrayQueue` for control and free leases. An `rtrb` byte ring per slot for outbound packets. `rtrb` rings for oracle pictures and advice. |
| The sector never wakes tokio | tokio's remote wake takes a mutex. The sector instead `unpark()`s its egress OS thread (a futex) once per tick, and the egress thread calls `send_datagram`. |

quinn, rustls and tokio allocate and lock internally. That is fine, because they live only on the
network threads.

**Measured:**
- `cargo bench -p bc-sector --bench sector` (everyone in one fight, the tick's halves timed apart;
  `SCALE.md` has the table): 448 pilots on the v37 wire, paced, 12.8 / 20.1 ms p50 / p99;
  replication is 85–90% of a crowded tick.
- Tick with 64 pilots (32 running the Orrery) and 256 drones in a dense fight: p50 1.1 ms, p99
  2.1–3.0 ms across runs, against a 33 ms budget at 30 Hz.
- Tick with 64 Lodestar pilots duelling in every playable frame (jammers, Aquilas, Full Salvos,
  about 200 missiles in the air) and 256 drones: p50 0.84 ms, p99 2.5 ms.
- Tick with 128 suits on the bodies (walking, hopping, crouching, digging, sleeping and waking),
  64 Antares hunting them with guns and missiles, and 256 drones: p50 1.2 ms, p99 3.3 ms.
- Live server under a 64-bot swarm flying all six frames (bots on the same 4-core machine):
  histogram p99 ≤ 4 ms, 0 hot-path allocations; worst tick 8–11 ms in most runs, and one run
  with a single 60 ms tick (1 overrun), when the machine stalled the sector thread. 0–53 of
  115,200 snapshots were dropped at a full egress ring across three runs.

## Tick pipeline (`Sector::tick`)

1. **Control:** Join (wake the suit a signed-in pilot left asleep, if it's still there; else claim a
   suit at the faction's spawn, clearing the longest-asleep sleeper if the sector is full), Leave
   (release it), Sleep (a signed-in pilot left: the suit stays, asleep; under survival, one parked
   in a landmark's hide spot is reported on the slot's ring, `Report::Parked`, for the pilot's
   record), Restore (at boot, put such a suit back, asleep, and answer on `SectorShared::restored`),
   Discard (take away one put back after the server stopped waiting for it), Respawn frame.
2. **Inputs:** drain each slot's ring into a 64-slot jitter buffer, and process acks (every
   datagram the client took, as bits: what each carried is retired, its suits' records made
   baselines).
3. **Oracle advice** in, with a 15-tick time-to-live.
4. **Apply inputs** for tick `T`: the client's command if it arrived; otherwise the last one with fire
   cleared (the same view delay). After 8 silent ticks the suit goes hands-off, keeping its states
   (and, for 30 ticks more, its lock-on: `LOCK.md`).
   Until a client is first heard from, "the last one" is the suit's own input (what a woken or
   restored suit was left with: the grip held), so a rider never lets go before its pilot speaks.
5. **`Sim::step`:**
   1. Drone AI (re-plans every 3rd tick, staggered). An Orrery seizure overrides the pilot
      (keeping the grip). Drones hunt riders from above and never push into a landmark.
   2. Specials: their cooldowns run down; the Eclipse follows MODE and drains energy; Full
      Salvo runs; a transformable frame changes form on MODE (`bc_sim::transform`, which the
      client's predictor runs too). Sleepers' specials don't run.
   3. Flight. First every suit's stat sheet is rebuilt (`bc_sim::tuning`) from its parts,
      systems, equipment and propellant's grade as they stood at the end of the last tick, which
      is what its pilot's client was just told. Then `bc_sim::ground::move_step` for every live suit: a free suit flies
      (Limb trim/RCS, per-axis thrust (damaged thrusters cough on ticks the owner's client can work
      out; an ion drive's share burns nothing, and drives a dry tank), propellant and any leak
      under the sector's flight rules (`tuning::FlightRules`: under
      anime rules only boost burns and the tank refills, on the ground too; the Welcome's ANIME
      flag tells the owner's client), G-strain against the pilot's own tolerance each way), swept
      against the rocks, the landmarks and the colony, which are crashes its pilot feels; a suit on
      a body is caught, walks, hops or lets go
      in the body's frame, and its world pose is derived from that. Wrecks drift, and so do
      sleepers (`sim/sleep.rs`: no flight assist, no attitude hold), unless parked on a body
      (held there, moving with it).
   4. Chunks (loose ore, limbs, hulks): free ones drift on closed-form segments, bounce off the
      colony, rocks and landmarks (relative to a moving surface), and expire.
   5. Rebuild the spatial hash (counting sort, 128 m cells).
   6. Record lag-comp history, so `history[T]` is exactly snapshot `T`.
   7. Cover (`sim/conceal.rs`): since when each suit has lain still, the hide spot it's in, which
      riders stand still (for replication), what each pilot could park on, and the counts for the
      metrics. Then missile locks build or fall apart on each launcher-carrying suit's designation.
   8. Guns: charge, heat, energy, arm cone, magnetism, spawn, lag-comp catch-up (the first rock,
      landmark or colony in the way stops it, and a rock is worn down by it). A shooter on a body
      fires from where it was on the body as its pilot saw it. The flamethrower (`sim/flame.rs`)
      burns what's in its cone every few ticks while it's lit, without lag compensation. A weapon
      on an arm the Talon has taken along waits.
   9. Projectile sweeps against per-part capsules (skipping parts that are gone), rocks, landmarks
      and the colony, in order along the path; shots wear rocks down until they shatter into ore.
      Then missiles (`sim/missile.rs`): the seeker (every third tick, blind to a suit that's gone
      dark), proportional navigation on the motor's Δv budget, and a proximity fuse swept against
      enemy suits, rocks, landmarks and the colony, each end a `MissileBurst`. A missile pool of
      1 024 is allocated with the sim; a launch into a full pool fizzles.
   10. Melee (`sim/melee.rs`), driven by each blade's `MeleeSpec`: swings sweep an arc (sub-steps
       per tick), the Talon's thrust drives its head out along the aim, twin weapons strike
       with a blade in each hand. Blades that parry clash; a stroke chips ore off a rock (not the
       one underfoot, unless the stroke is aimed down into it) and cuts a part off a hulk.
   11. Damage resolves in order: limbs come off as chunks, overflow spills to the torso, a blow
       through thinned armour may reach a system inside the part (rolled with `hash01`; a struck
       reactor scrams, a cockpit concusses, actuators jam), suits die and leave hulks (spilling
       their holds).
   12. Salvage: grab, stow, throw, jettison, and sales at the dock. Presses are edges against the
       previous tick's buttons, so this runs before they're recorded.
   13. Heat, energy, statuses (a scram's and a concussion's timers; damage control mending one
       damaged system at a time), the Orrery strain (seizure and lockout), respawns.
   14. The Orrery rollouts (staggered every 3 ticks per pilot).
   15. Shattered rocks grow back once no suit awake is near, nor a sleeper in the way (checked
       every 30 ticks).
6. **Sleepers' fates** (destroyed, or cleared for room) onto the notes queue, for the server to tell
   their pilots; under survival, the records of those in hide spots hit this tick onto
   `SectorShared::reparked`, for their pilots' records.
7. **Tactical pictures** for the Orrery pilots (≈4 Hz), only when an external oracle is attached.
8. **Snapshots** for each client, straight into its ring: every suit's record quantized once for
   all of them, then per client its first datagram and, while its budget allows and suits are left
   to send, up to two more. The egress thread is unparked.

## Netcode

- **Transport.** WebTransport (HTTP/3 over QUIC). Unreliable datagrams carry inputs and snapshots;
  one reliable bidirectional stream carries the handshake (and wallet sign-in), roster and respawns.
  - Dev servers use a self-signed ECDSA P-256 certificate, valid 14 days. Browsers pin it with
    `serverCertificateHashes`, served at `/cert-hash`. Production should use a real certificate.
- **Inputs.** One `InputCmd` per tick. Each packet repeats the last 4 commands, so a single loss
  costs nothing. A client that sends several ticks at once sends them as overlapping windows, so
  every command still travels twice. Toggles (flight assist, the Orrery) are sent as states, never as
  presses. The client quantizes its own commands before predicting with them, so it simulates
  exactly what the server decodes.
- **Clock.**
  - The client estimates server time from snapshots (asymmetric filter, RTT/2 compensation).
  - RTT comes from the echo of its latest input packet minus how long the server held it. A hold
    of 255 ms is saturated and is not used as a sample.
  - It runs its input clock `lead` ticks ahead of the server. It steers `lead` so that the *lowest*
    input buffer the server reports over the last second (`input_health`) stays at about 2 ticks:
    it lengthens `lead` at once when the buffer runs low, and shortens it slowly. A steady sender
    ends up with a short lead. A bursty one (a slow agent, a tab rendering at 2 fps) gets a long
    enough lead that its commands still arrive in time.
  - Snapshots stamped late by a page that stalled arrive in a burst, so a late one moves the
    estimate back at most 0.05 tick; only 15 far-late ones in a row (the server's clock really
    moved) move it back all the way.
  - What is drawn runs on eased clocks. The time the own suit is drawn at (the input clock) and the
    time everyone else is (the view) follow their estimates on a critically damped spring,
    snapping only when more than 4 ticks off, so a correction never makes anything on screen
    lurch. Commands are scheduled on the raw estimate; the view time they carry for lag
    compensation is the eased one that was drawn.
  - The docking hub, with the bays' doors on it, is drawn on the own suit's clock while the pilot's
    own launch is watched (`clock::HubClock`), then eases back to the view: a door moves 40 m/s, so on
    the view clock the suit left it 8 m or more to one side.
- **Browser network loop.** The browser runs the network loop on an 8 ms timer as well as once per
  rendered frame. Receiving, clock sync, the autopilot and sending inputs therefore keep their
  30 Hz cadence even when rendering is slow. Datagrams are stamped with their arrival time by a
  receive task, so timing never depends on the frame rate.
- **Prediction.** The own suit is stepped with `bc_sim::ground::move_step`, the server's own step
  (flight, or surface contact on a body), and reconciled on every snapshot by replaying the
  unacknowledged commands. Measured error over a 100 ms-RTT, 5%-loss link: p99
  **0.1 mm**.
  - A tick the client sent nothing for (a stall) is flown on the server's stand-in for it
    (`InputCmd::stand_in`: the last command again without firing, then hands-off), in the replay
    and as it goes.
  - Every tick flown is kept, and the own suit is drawn between the last two, a tick behind the
    input clock: position and velocity lerped (exact for the integrator), rotation nlerped. Drawn
    tick by tick instead, a suit at 540 m/s would jump 18 m at a time against the smoothly moving
    camera.
  - A correction is measured where the suit was drawn, and blended out on a critically damped
    spring in position and rotation, so the drawn suit keeps its place and its pace at the moment
    of the news and bends onto the new path. Only a new life, or a relocation of more than 150 m,
    cuts (and cuts the camera).
  - A change of form is predicted too. The predictor seeds the form from the snapshot (its frame,
    and the special timer counting a change down), then steps it with each replayed command before
    flying it, as the server does. The thrust cut is applied on top of the replicated thrust
    factor on both sides, so an Altair changing form every 3 s still predicts to p99 0.1 mm.
  - Lag compensation resolves shots against the capsules of the form a suit has now, not the one
    it had at the shooter's view time (a change takes 24 ticks; the rewind is at most 8).
  - The arms are predicted too (`bc_sim::arms`). A blade's lunge drives the suit, and busy arms (a
    strike under way, or a weapon fired in the last 6 ticks) cut limb trim's turning to 0.6 of what
    damage leaves it. The snapshot carries the arms: the strike's phase and timer, how lately a
    weapon fired, each mount's wait and a missile salvo under way. The predictor rolls them on
    with each command as the server's specials, weapons and melee steps do (choosing and advancing
    a strike are the same functions on both sides). So the ticks it flies ahead of any news lunge,
    and turn, as the server's suit will: over the bad link, a pilot swinging every 2 s and firing
    bursts between is first predicted to p99 0.5 mm, where carrying the snapshot's arms over the
    ticks flown ahead missed by 2–4 m on every swing.
  - G-strain arrives exactly (`f32`), so a blackout starts on the same tick on both sides. A crash's
    jolt is the flight step's own (`flight::crash`), so a knock-out is predicted with it.
  - While the Orrery flies the suit (a seizure) the pilot's commands aren't what it flies, so it's drawn
    from the server's state carried on at its velocity and spin, and each snapshot's correction
    blends out.
- **Interpolation.** Everyone else is drawn `interp_delay` ticks (2–6, adaptive) in the past, with
  Hermite interpolation of position and velocity and normalised lerp of rotation. A suit on a body
  is interpolated in the body's frame and then composed with the body's pose at the view time
  (below, "Bodies and frames").
- **Lag compensation.** A shot carries the shooter's view time (`view_tick_q4`). The projectile is
  flown through the recorded history from that time to now, at most 8 ticks. During catch-up, flight
  step `k` is tested against `history[view + k]`; afterwards it continues against the present.
  Either way, it meets targets where the shooter saw them, and the rocks, landmarks and colony
  where they were then too.
  - A melee strike samples the world over its stroke, each sample rewound by the pilot's latency
    when the strike began (not frozen at that moment, which would leave a fast target behind).
    Its broad phase is widened by how far a suit can move in the rewind, as a shot's is.
  - Brains (the drone brain in bots and the browser autopilot) aim at targets as they will
    be at the tick the server resolves the shot against (`InputContext::resolve_tick`), which is
    later than the view when the view is more than 8 ticks old.
- **Snapshots.**
  - Every datagram fits in `min(1100 B, the connection's max datagram)`, never fragmented. Each is
    numbered on a stream (the sector and the seat) and acked by the client's input packets, the
    newest and the 32 before it as bits (`bc_proto::ack`; `PROTOCOL.md`, "Acks, deltas and parts").
    A client takes a stream's datagrams in order, whole or not at all.
  - Contents: header, full-precision own state, the Orrery info, events repeated until acked (beam spawns,
    hits, kills, clashes, seizures, parts coming off, rocks shattering, "left your sensors"),
    changed rocks, missiles in flight (at most 12: those tracking the client, then the nearest
    within 5 km), then as many entities as fit, chosen by a per-client priority accumulator over
    what that client's sensors can see (a rider standing still counts a tenth), then salvage
  chunks.
  - **Suits' records are deltas** against the newest record of the same suit the client acked
    (`bc_proto::entity`: velocity, position carried on from the baseline, rotation and aim in
    small or medium integer differences, flags and parts same-or-new): 30 bits for a suit at rest,
    about 90 for one manoeuvring, against 212 whole. The sector sends one only against a record
    sent fewer than 16 of the suit's records ago, and the client keeps the last 16 of each suit
    (`bc_client_core::baselines`), so it always has it; both ends hold codes, so what the client
    rebuilds is the whole record to the bit (`tests/deltas_net.rs`, over a link losing 10% and
    reordering). A new seat or sector starts the records whole again.
  - **More than one datagram a tick.** While suits are left to send and the client's budget
    (`SectorConfig::rate`, 64 KB/s, a bucket of two ticks) holds a full datagram, up to two more go
    (`header_flags::MORE`), carrying only suits, down the same priority order.
  - **The pace.** A tick that took more than half its period sends less the next (every client's
    budget and the suits listed shrink by a fifth, to a fifth at least), and one under a third
    sends more again (`replicate::pace_after`, `/status`'s `pace_pct`): what's sent shrinks before
    the tick overruns (Gates' degradation ladder; TiDi is for what's left).
  - About 31 KB/s per client at 30 Hz with one datagram a tick (measured under the swarm before
    v37).
- **Chunks and rocks: dirty until acked.** Each snapshot's record lists the chunks (id, generation,
  version) and rocks (id, version) it carried; an ack promotes them to what the client holds. A
  chunk is sent whenever what the client holds differs from the server's (a new segment, a grab),
  nearest first, and a Gone record when it leaves the client's range (3 km, or 3.3 km for one it
  already has) or the world. A drifting chunk costs nothing after that: its segment is closed-form,
  and the server moves it on exactly the quantized segment it sent, so every client computes the
  same pose to the bit. Events and entities leave room for up to 16 rocks and 6 objects when some
  are waiting.
- **Wrecks become hulks.** A destroyed suit's wreck moves as its hulk does. Clients draw the wreck
  (with its death blasts) while it's replicated, and the hulk after it leaves; the Kill event names
  the hulk, so it isn't drawn twice.
- **Beams** are one spawn event each: they fly straight at constant velocity, so every client draws
  the whole flight from it. The shooter draws its own shot immediately and matches the server's
  event by `shot_seq`.
- **Stream weapons** (gatlings, machine guns, head guns) and the flamethrower send nothing per round:
  clients draw tracers and flame from the firing flags, at each weapon's speed and colour. What
  they hit arrives as Hit events.
- **Missiles** are listed in each snapshot (those tracking the viewer first) and interpolated;
  their bursts are events. The client counts what it sees of each kit (`World::kit`) as snapshots
  arrive, so tests don't depend on how fast the page renders.
- **Interest management** is the sensor model: clients only learn about what their suit can
  detect. One question, `Sim::detects(viewer, j)`, answers it for replication, for drone and
  the Orrery perception and for locks, so the Eclipse hides a suit from all of them at once.
  Designations (lock targets) are raw client input, so they're read through `Sim::designation`,
  which keeps only a live hostile on the designator's sensors.
- **Sign-in and pilots.** A Hello may ask to sign in with a wallet (SIWE; see `PROTOCOL.md`). The
  session task does the challenge, the signature check and the pilot registry's bookkeeping
  (`bc-server/src/pilots.rs`) before the sector hears of the pilot, so none of it touches the tick.
  Records go through the `PilotStore` trait: in memory today, plain serde data so a Redis or Mongo
  store can keep them as they are. One session per wallet: a new one takes the pilot over.
  The side a pilot flies for is the session's to say before the Join (`net::game::side`), whatever
  the Hello asked: every human pilot flies for the Colonies, and so does a claim to the Almagest, the
  drones' own; an agent may fly for the Alliance. The Welcome carries it, and the client takes its
  friends and foes from it.
- **Sleepers.** A signed-in pilot's session ends with `Control::Sleep` instead of `Leave`, and the
  record keeps which suit (slot and generation, for this server run). The next session's Join
  carries it back (`Comeback`), and the sector wakes it if it's still there. The sector reports
  sleepers destroyed or cleared on a lock-free queue; a server task turns them into news for their
  pilots (`pilots.rs`), read out as a Notice when they're back.
  - Under survival, a suit parked in a landmark's hide spot outlives the server. The sector puts a
    `Report::Parked` (a `bc_sim::sim::ParkRecord`: the landmark, the body-frame pose and stance,
    and the suit's kit) on the slot's report ring before it frees the slot, and the session saves
    it in the pilot's record (`PilotRecord.parked`). At boot, before sessions are accepted,
    `GameShared::restore_parked` reads every record (`PilotStore::all`) and sends the sector a
    `Control::Restore` for each that is still in a bay marked out and still names this build's
    landmarks (`LANDMARKS_VERSION`). The sector answers each it put back on
    `SectorShared::restored`, and the record then names that sleeper, so the pilot's next Join
    wakes it as any other. Any fate of the sleeper clears `parked` on disk, so a hidden suit
    destroyed while its pilot is away is never put back; every hit on it replaces the record with
    what's left of it (`Reparked`, newer by sector tick), so limbs shot off don't grow back with a
    restart. While the pilot's session is live (leaving, it saves the record it has), that news
    waits on the session and is applied once it ends (`Pilots::release`, `apply_park_news`); a fate
    that comes before a restored suit is bound to its pilot is kept for the binding
    (`Pilots::bind_restored`); and a restore answered after the 2 s wait, its record already let
    go, is discarded again (`Control::Discard`).

- **Survival: the hangar, off the tick.** A pilot's hangar (credits, stores, the suit in the bay,
  job queues) lives in their record and in their session task, never in the sector. Its messages
  ride the control stream as JSON frames of their own (`bc_econ::wire`, frame tag 11): requests
  up, and the hangar, the exchange and the watched book down whenever they change (the market at
  most every 2 s). A launch hands the sector a `Loadout` on the Join (`Control::Join { launch }`):
  the suit enters the sector as it was built, in its pilot's bay (`bc_sim::colony::hub::bay_of_slot`):
  it rides the bay's catapult cradle in the door on the spinning bay ring (`Body::Bay(n)`, a closed
  form of the tick like a landmark, so the owner's prediction rides it exactly) until the pilot's
  client lets go of the grip as the catapult's cut ends, and is thrown out of the door at 40 m/s
  (`colony::hub::BAY_LAUNCH_SPEED`) on top of the ring's own 125 m/s. In the cradle its weapons
  and form are held (`Sim::bay_law`) and nothing hurts it; a pilot who leaves before the throw
  takes the suit straight back in (`Report::Home`). Docking is `Control::Dock`; the sector answers on the slot's report ring (`SlotLease::reports`, an
  `ArrayQueue` of 8, preallocated) with a `Homecoming` (what's left of the suit, its hold, what it
  held, its bounties) or a refusal, and reports a suit lost the same way. The session applies them
  to the hangar and saves the record. The exchange is one `bc_econ::Exchange` behind a mutex in the
  server (`market.rs`): the tick never sees it. With `--data-dir`, records and the exchange are
  files (written atomically; the exchange every minute and on shutdown). The Charter Board's file
  is written the same way, and also at once, before the pilot's record, when the Board takes on
  something the record will say it has: a certificate's rifle (the exchange too, whose colony desk
  it came from; the record keeps the `certified` flag), and an ace's bounty or a patrol's reward
  waiting at its desk (the record keeps the sortie's line), so a restart between them can't leave
  a pilot certified, or paid on the sheet, with nothing waiting. When its desk hands what it held
  over, the file is written straight after the record that now holds it, so a restart can't hand
  it over twice. Each file takes one write at a time (`Charter` and `Market` hold a tokio mutex
  over the write), so a session's can't interleave with the clock's.

## Bodies and frames: suits on moving ground

A suit can land and walk on a rock of the field, on Hermit, or on Fornax, which rolls and drifts
(`DESIGN.md`, "Surfaces"). This is how that stays exact for every player at once, in the integer
tick, under the hot path's rules.

**Bodies are closed forms in the integer tick** (`bc_sim::bodies`).
- A landmark's pose at tick `t` plus a fraction is `landmark_pose(def, t, frac)`: its spin and orbit
  phases are `((t % period) as f32 + frac)` over a whole number of ticks, through libm. Rocks don't
  move.
- Every consumer evaluates the same code at the tick it needs: the server and the predictor at
  `(t, 0)`, lag compensation's rewind at `(spawn_tick + k, frac)`, the renderer at the view time.
  They agree to the bit, a phase never drifts however long the server runs, and **body poses never
  travel on the wire**.
- Surfaces are exact signed distance functions in the body's frame (`Shape::probe`: distance and
  outward normal): an ellipsoid (rocks, Hermit) or a union of rounded boxes, a rounded cylinder, a
  capsule (Fornax), minus sphere cuts (the hide spots' bowls). Sweeps are analytic for an ellipsoid
  and its cuts, and conservative sphere tracing for a union: at most 48 steps, never stepping over
  the 6 m of Fornax's thinnest feature. Fixed work, libm only, no allocation, and a bounding-sphere test
  turns away first every query nowhere near a landmark.

**Two frames.** A free suit lives in the sector's frame. A suit on a body (on its feet, aloft in its
grip, or parked) *is* an `Anchor` in the body's frame: its position, rotation, velocity and spin
relative to the body, and its stance. That is what's authoritative, what the state hash covers,
and what travels (the own state's exactly). Its world `FlightState` is derived from it every tick
(`ground::derive`: position `P + R·local`, rotation `R·rot`, velocity the surface's there plus
`R·vel`), before the spatial hash and the lag-comp history are written. So the hash, the history,
weapons, sensors and AI see a rider as they see any suit, and nothing drifts however long it rides:
the world pose is one composition off, recomputed every tick, never accumulated.

**One mover.** `ground::move_step(bodies, mover, cmd, ctx, dt)` is the only thing that moves a live
suit: the server runs it for every suit, and the owner's client runs it to predict its own.
- It decides the transitions at the start of the step from the step's own inputs (the body gone,
  the grip cleared, a hop, a catch), and touchdown, walking off and losing the grip from the step's
  own result. Both sides therefore catch, land and let go on the same tick.
- A free suit takes `flight::step_in`, numerically unchanged (`step` is split into `integrate` and
  `world::constrain`, proven bitwise). A suit that never arms the grip and never nears a landmark
  flies bit for bit as it did before bodies existed, which is why the older goldens didn't move.
- On the ground the step is kinematic. It places the origin over the surface with `place`, which
  never reads the suit's rotation, so the own state's 16-bit rotation can't perturb a replayed
  position. Aloft is `flight::integrate` in the body's frame, with grip gravity and the descent
  brake added.
- The rider's own body is the only geometry it ignores. Other rocks, other landmarks, the colony
  and the sector's box stay solid to it; if one moves it, the anchor is re-derived from the result.

**Invariants**, asserted for every suit on every tick of the surface tests
(`tests/common::check_invariants`):

| | Invariant |
|---|---|
| I1 | A rider's world pose (and a parked sleeper's) is bit for bit its anchor composed with its body's pose this tick. |
| I2 | A rider's body is known and alive (a rock that broke this tick lets its riders go on the next). |
| I3, I4 | An awake free suit, and a wreck, have no anchor. |
| I5 | A sleeper resting against a body without standing on it is at rest on it. |
| I6 | A grounded suit's feet are within 1 cm of the surface after its step, unless a wall stopped it, when it stands where it last stood. |
| I7 | The stance is on a sixteenth-metre grid, from 6 m (crouched) to 9.125 m (standing). |
| I8 | No landmark's surface moves faster than 5 m/s (a content test: Fornax's worst is 2.87 m/s). |
| I9 | A still body's surface velocity is exactly zero, positive-zero bits: never worked out as 0·r. |
| I10 | `flight::step` and `step_in` are numerically unchanged. |
| I11 | A rider is slower than 30 m/s over its body aloft, 28 m/s on the ground, and its local position fits the wire. |

**Step order.** Flight (`move_step`) → chunks → wrecks → the spatial hash → the history (world
poses, right for riders by I1) → `cover_step` → locks, guns, projectiles, missiles, melee, damage
and the rest (see "Tick pipeline"). `cover_step` caches what concealment needs once a tick (since
when each suit has lain still, its hide spot, still riders, what pilots could park on); concealment
itself is worked out on demand, so a hidden suit that fires shows in the same tick's snapshot.

**One clock for the bodies.**
```
server tick T:  body(T) ∘ L(T) → world → history[T] → snapshot T
client:  t_view = server_now − interp_delay (2–6)   every body, every other suit and rider
         t_own  = server_now + lead − 1             the own suit (free: its world pose; on a body: its local pose)
         G      = t_own − t_view                    typically 5–8 ticks; about 50 on a bursty link
```
Every body is drawn once, at `t_view`. Another rider is drawn at `body(t_view) ∘ L(t_view)`: exactly
the server's history, which is what lag compensation tests a shot against. The own suit on a body
is drawn at `body(t_view) ∘ L(t_own)`: its feet on the deck as drawn, but off its true world pose
by the surface's speed over G ticks.

| Error (worst case) | Rocks, Hermit (still) | Fornax (≤ 2.87 m/s) | The colony, were it walkable (177 m/s) |
|---|---|---|---|
| Another rider drawn vs the server's history at `t_view` | ≤ 7.8 mm (the wire's steps) | ≤ 7.8 mm | – |
| The own rider's feet vs the deck as drawn | 0 | 0 | – |
| The own rider drawn vs its true world pose, `v·G/30`, at G = 2, 5, 8, 50 | 0 | 0.19, 0.48, 0.77, 4.8 m | 12, 30, **47**, 295 m |
| The own shot's or blade's origin vs what its pilot saw | 0 | 0 for G ≤ 8; `v·(G − 8)/30` past that (4 m at 50) | – |
| A free own suit vs a landmark it flies beside (drawing only) | 0 | 0.77 m at G = 8 | – |
| Spin phase after any uptime | 0 | 0 | 0 |

The colony's column is why its hull isn't walkable yet. Measured over a 100 ms, 5%-loss link
(`bc-sector/tests/netcode.rs`): the own rider was drawn within `2.87·G/30 + 5 cm` of the server on
every frame (worst 0.48 m at G ≈ 7); other riders within 1.7 cm of the server's history (p99); and
prediction on Fornax's deck stayed within 0.1 mm in the body's frame (p99).

*Rejected: drawing the bodies at `t_own`.* The own suit would then be exact, but every other rider
would be off the history by `v·G`: every shot at a rider would need a rewind in the body's frame,
and free suits beside a body would be drawn off it. The own suit is one observer; every other rider
is a target.

**The view shift.** A shot or a blade from a suit on a moving body starts from where its pilot saw
it: on the body as it was at the shot's view time (`Sim::as_seen_on_its_body`, in `fire` and in
`melee_sweep`; the client's `Predictor::as_seen` for its own predicted beam). The pilot saw every
target at that time, since lag compensation rewinds them there, and saw its own suit on the deck as
the deck was then. So the shot starts exactly there, whoever it's aimed at: on the same body,
another, or flying free. On a still body the shift is nothing, and is skipped. Measured on Fornax:
the server's muzzle matched the client's drawn beam origin, p99 under 1 mm.

**Lag compensation** keeps its world-space history unchanged: it is exact because riders are
recorded as `body(T) ∘ L(T)` (I1) and drawn as `body(view) ∘ L(view)`. The rewind sweeps landmarks
at the rewound time, where the shooter saw them. Missiles and flame aren't lag-compensated, and meet
bodies at the present tick. The broad phase's 170 m pad stays: a body adds at most 0.77 m.

**Frame switches don't pop.**
- *The own suit.* Landing or letting go changes how it is drawn (from `P(t_own)` to
  `body(t_view) ∘ L(t_own)`, or back), a jump of at most `v·G`. It is handed to the drawn suit as a
  correction and blended out on the same spring as any other, never cut. While on a spinning body,
  a correction still being blended out turns with the deck.
- *Other suits.* A track whose samples straddle a switch converts the earlier sample into the later
  one's frame at the earlier one's own tick (both exact), and interpolates there: continuous in
  position and velocity.
- *Prediction.* `reconcile` seeds the anchor from the own state (body-local; position and velocity
  are `f32`, exact). When the kept sample and the server agree on the body, the error is measured
  in the body's frame. A `RockBreak` at tick B lets riders go at B + 1, and the predictor marks the
  rock dead from then only, so replays before the break still stand on it.
- *The aim.* While the own suit stands on a spinning body, the browser turns the aim with the deck,
  so a still mouse holds its bearing on it.

**Precision.** Each sector is one `f32` frame (±32.8 km), and each body one of its own; nothing is
ever expressed in a bigger frame.

| Where | Resolution |
|---|---|
| A rider's state (body-local `f32`) | 61 µm at Hermit's 900 m; 30 µm at Fornax's 385 m; 3.8 µm at 60 m |
| Its composition into the sector, `P + R·L` | one world ulp: 0.98 mm at 8–16 km, 1.95 mm at 16–32 km; recomputed every tick, never accumulated |
| On the wire | riders 1.5625 cm in the body's frame; free suits 3.125 cm in the sector's |
| Phases | exact integers modulo the period; the drawing's fraction adds at most 0.0039 tick (0.1 mm of Fornax's orbit) |

**Bandwidth.** The cap is unchanged: 1 100 B × 30 Hz, 33 KB/s a client. A rider's record is 191
bits, 17 fewer than a free suit's, and the own state grows by 4 bits flying free and 18 or 24 on a
body. A datagram still holds 38 free suits, or 41 riders (`PROTOCOL.md`). A rider standing still
counts a tenth in the priority, and its record says the same thing every time but for its flags
and parts, so it is drawn with no jitter at all. Measured with a 256-byte client and 24 suits on
Hermit, half of them still: the walkers refreshed at 13.3 Hz and the still ones at 1.5 Hz, where
all walking they get 7.4 Hz.

**CPU.** A tick poses each landmark once (two sincos pairs). A suit on a body costs about six probes
(each at most eight primitives and a cut on Fornax), a turn or a flight integration, a rock-box
query and a bounding test or two: by count some 1.5–2 µs, so under 1 ms were all 512 suits
attached. A free
suit with its grip armed adds the search for a surface to land on (pilots only, about 0.3 µs). A
shot or missile adds two bounding tests and the colony's analytic sweep. `cover_step` is O(alive
suits) plus at most four sphere tests per rider. Nothing allocates: the new per-suit arrays and
`cover_step`'s scratch are sized in `Sim::new`. Measured (`benches/tick.rs`): 128 riders on
Fornax, Hermit and the rocks (about 69 on their feet and 9 aloft on any tick, the rest asleep or
flying), 64 Antares firing guns and missiles at them, and 256 drones tick at p50 1.2 ms, p99
3.3 ms, in line with the duels without bodies.

**Sectors and handoff.** Bodies are sector content and riders are sector-local: a `BodyRef` names a
body of this sector. Every landmark's reach is at least 2 km inside the sector's limit, and the
grip lets go 40 m off a surface, so a rider can't reach an edge; handoff, when it comes, takes a
suit only when it is free. Persisted parks carry the landmark and `LANDMARKS_VERSION`, which moves
with the protocol version on any change to the landmarks.

**On foot.** A pilot out of the suit is a box 0.6 m across and 1.8 m tall under the gravity of
where it stands (`bc_sim::foot::Walker`): it slides along walls, steps up kerbs, benches and stairs
(`STEP`), jumps and falls, against a `foot::Solid` (the bay's layout, the ring's town and the base's deck
through `foot::DeckGround`). Like `move_step` it is one stepper, shared: the browser's own walk steps it at
frame rate (`Walker::step`, substeps of 1/120 s), and the tick will step it in exactly four of them
(`Walker::tick`, never `step(DT)`'s subtracting loop). Its trig goes through libm, so the two agree to the
bit (`FOOT_GOLDEN`, native and wasm; `no_alloc`). The car a pilot drives is shared the same way:
`bc_sim::car` (the bicycle model, its whole state its seven fields; `CARS_GOLDEN`), with a `tick` of fixed
substeps. None of it is in the sector's tick yet (`docs/OPEN_CITY.md`, "The street in the tick").

**Planets and moons, later.** A moon is too big for one `f32` frame (0.125 m steps at its 1 737 km
radius), so a lunar sector *is* the moon-fixed frame: a tangent patch ±30 km across, where the
ground is still in sector coordinates and the moon's turn never enters the simulation. Its surface
becomes a heightfield tile with a bounded slope (heights worked out without cancellation:
`h = (x² + z² + y² + 2yR)/(|p − C| + R)`, never materializing the centre), and grip gravity becomes
the body's own (1.62 m/s²). `move_step`, the wire and the interpolation carry over unchanged, since
they already work as "a body's frame and a probe". A seamless map would key positions by
`(sector, f32 local)`, or by `i64` millimetres.

## The colony inside

The First Colony is a ring 6 km across and 2 km wide (`RING.md`): its docking hub, with the pilots' bays and
the base's deck, and a town on the ring's floor (`FREE_ROAM.md`), 18.85 km round. None of it is stored or
sent. It's a closed form of where you ask, in `bc_sim::colony`, `no_std`, allocation-free and deterministic
like the rest of `bc-sim` (`TOWN_GOLDEN`, `STREET_GOLDEN`, `CENSUS_GOLDEN`, `DAY_GOLDEN` in
`tests/determinism.rs`, and the `no_alloc` tests), so the browser and the server see the same walls, and
every screen the same traffic and crowds.

- **Decks.** A place inside is walked in its deck's unrolled coordinates (`colony::deck::DeckPos {deck, x,
  s, h}`: across, round, up towards the axis), walls plumb to the axis, so a building is a box and collision
  is box against box. There are two decks: the base's in the hub (0.4 g) and the town's on the ring (1 g).
- **The day** is the tick's (`colony::time`): the louvres' opening (`mirror_beta`), the light's height, the
  lamps. Every client's colony shows the same hour.
- **The town's plan** (`colony::town`, `content::town`): twelve districts of twelve cells round the ring, its
  blocks in columns across it, what stands on each worked out by an integer hash. The walker, the cars, the
  server's checks and the meshes all read the same boxes. `colony::roads` finds a way through its streets.
- **Its traffic and people** (`colony::street`) are closed forms of the tick, never in each other's way:
  cars run round the ring in lanes that never cross, people keep to the pavements round their own blocks.
  `colony::census` says who each of them is (a name, a home, a job).
- **What a pilot does to it** is the server's, off the tick: `bc-server`'s `street` holds what was taken
  out of the closed form (somebody knocked down, a car driven off, a fare), by district with a version each;
  `crowd` who has been frightened; `watch` and `dispatch` a pilot's heat and the units sent after them
  (`colony::watch`'s tables); `brawl` the fights on foot.
- **Drawing it** (`bc-client/src/town.rs`): a render layer of its own, in the frame upright where the view
  stands, so nothing is ever far from the origin; cells built within the frame's budget at three distances
  (`bc_client_core::town_mesh`), painted by `shaders/town.wgsl` in the station language. `hour.rs`'s colour
  script drives the light, the exposure and the grade.
- **Its life drawn**: `bc_client_core::life` picks the nearest people and cars up to the tier's caps and
  `bc-client/src/life.rs` draws them from pools made once, all with one material: what changes, an
  indicator's flash included, rides in each `MeshTag` (`life_lib.wgsl` keeps the layout `life`'s tests
  read). Figures are posed by swapping meshes from a bank of frames (`life_mesh`), with no skinning.
- **Being there** is the hangar's business (`bc_econ::wire`: `enter_town`, `leave_town`, and Bay Row's pair;
  `place` in the hangar's update). Walking is the client's, as in the bay.
- **The people** ("the plaza") stay off the tick too. A pilot on a deck sends their pose 15 times a second
  (`bc_proto::presence`, datagram kind 3); their session task checks it against the closed form (in the
  walls? too far from the last?) and keeps it in `bc-server`'s `plaza` (a `Mutex`ed map: the session tasks',
  not the sector's). Every 100 ms each session sends its pilot the people near them (kind 4) with the
  sector's tick, which keeps the client's clock on foot; in the bay it sends just the tick, twice a second.
  Clients draw people 200 ms behind, between the poses heard (`bc_client_core::plaza`), as figures in flight
  suits of their own colours (`figure`, `bc-client/src/people.rs`). People never enter the sector's
  simulation: nothing to predict or rewind, and nothing on the hot path.

## AI layers

| Layer | Rate | Where | What |
|---|---|---|---|
| Reflex | every tick | `bc-sim` (deterministic, allocation-free) | Drone utility AI, fire control, the Orrery rollouts and the local oracle; the kit-aware pilot (`ai::kit`, profile `PILOT`) that agents and the autopilot fly with |
| Tactical | ≈4 Hz per the Orrery pilot | `bc-orrery` worker (async) | `TacticalOracle`: typed advice with probabilities. `JevOracle` runs a batched Jev call |
| Strategic | seconds | external agents | Bot SDK today; MCP and a Python gym on the roadmap |

**Jev integration.**
- The request is `POST /v1/systemone` with one `state` document and every question at once:
  - target (choice)
  - each threat's next maneuver (choice over the 7 hypothesis labels)
  - evasive action (choice)
  - threat level (score: low / moderate / high / lethal)
  - flanked (noul)
- The state is named buckets ("close (under 1 km)", "closing fast", "left arm destroyed") because
  Jev is weak at numeric precision. All arithmetic stays in the simulation.
- The answer is parsed tolerantly: score probabilities are keyed by level index, and noul answers
  carry no confidence.
- It is blended with the local oracle as `p ∝ p_local^½ · p_jev^½`.
- Failure handling: 400 ms timeout; a circuit breaker opens after 3 failures in a row, for 10 s.
- The API key stays on the server.

## Determinism

The server (native, glam `scalar-math`) and the browser (wasm32, no SIMD) run the same `bc-sim`
code. Every transcendental function goes through the pure-Rust `libm` (`bc_sim::math`). The
`determinism` test hashes 600 ticks of a busy scenario and gets the same golden value on x86_64 and
on wasm32 (under Node, via `wasm-bindgen-test-runner`). Never enable glam's `fast-math` or wasm
`simd128`. The bodies' poses are closed forms in the integer tick through the same libm, so a
spinning station is where it is to the bit on both (`SURFACE_GOLDEN`: suits landing, walking,
hopping, hiding, sleeping, digging their rock out from under them and taking off as a bird, under
fire, beside 4 drones).

## Verification

| Test | Proves |
|---|---|
| `bc-proto/tests/roundtrip.rs` | Codecs round-trip within ½ LSB; decoders never panic on arbitrary bytes. |
| `bc-sim/tests/no_alloc.rs`, `bc-sector/tests/no_alloc_sector.rs` | 0 heap operations per tick with 64 clients + 256 drones, with the Lodestars duelling, with 32 missile boats keeping 500 missiles in the air, and with riders on every body walking, hopping, crouching, hiding, digging, sleeping and waking under fire (a rock shattered under them), and under survival parking in the Aft Well and being restored. |
| `bc-sim/tests/determinism.rs` | Identical state hash on native and wasm32, for the reference scenario, for suits flying into rocks and firing through them, for a salvage run, for the Lodestars duelling with every blade, for sleepers, and for suits on the bodies; the generated debris field is identical too. |
| `bc-sim/tests/kit_ai.rs` | The kit-aware pilot, each Lodestar against three Corvus and a Cetus: Antares locks on and opens fire, Algol closes jammed and reaps, Canopus fires missiles, Thuban lands its fang and flame, Altair flies out as Aquila and fights unfolded. |
| `bc-sim/tests/{missiles,full_salvo}.rs` | A lock builds in half a second in its cone and falls apart twice as fast; a guided salvo runs down a crossing target; a target faster than the motor's Δv outruns it; a jammer breaks the seeker's hold where a plain break doesn't; missiles pass friends and burst at the end of their life; a full pool swallows launches. Full Salvo fires everything for 3 s, then locks the suit out and cools down. |
| `bc-sim/tests/jammer.rs` | A jamming Algol leaves its enemies' sensors (past 150 m for eyes), drones and the Orrery lose it, allies see it shimmer, locks on it drop and its own go unnoticed; firing or striking breaks it for 2 s; it drains energy and needs a fifth of it to engage. |
| `bc-sim/tests/ranged.rs` | The flamethrower burns within its cone and reach only, a round a burn, and overheats its target; the Talon takes the flamethrower's arm along; stream weapons fire without spawn events; the claw shield flies at its speed. |
| `bc-sim/tests/{content,melee}.rs` | Every table row sits at its id and the Lodestars fly as designed; every blade reaches as far as its row says and mines, twin blades strike once each, the Talon thrusts where it's aimed, the Pincer Strike is Canopus's special, only blades that parry clash, and a blade meets a target it chases at speed as its pilot sees it. |
| `bc-sim/tests/{flight,combat,fire_control,lagcomp,drones,orrery,field,salvage}.rs` | Rocket equation, FA, blackout (the G envelope each way, the brain's oxygen, crashes and what isn't one), no tunnelling, arm loss, charge, sabers and clashes, lag comp (and its clamp), drones fight to a kill, the Orrery accuracy, calibration, seizure, magnetism; suits stop at rocks at 2 km/s and rocks stop shots; limbs come off as chunks and shots pass where they were, hulks, bounces, expiry, lighter suits. |
| `bc-sector/tests/salvage_net.rs` | Over the same link: chunks reach the client exactly as the server moves them, across bounces; chunks that go leave the client; a kill hands its wreck to its hulk; changed rocks arrive; a miner under survival rules docks and brings its haul home. |
| `bc-sim/tests/survival.rs`, `bc-sector/tests/survival_net.rs` | A suit launches as it was built (parts missing, worn, weapons not fitted that don't fire, what's in the tank); it docks only at rest in the dock, awake, and goes home with its hold and what it holds; the colony pays bounties on drones; a pilot shot down stays down. Through the sector: no loadout, no suit; launch, dock and home with the hold on the slot's report ring; a suit lost is reported, then its pilot goes home. The `no_alloc` tests cover survival ticks too. |
| `bc-sim/tests/{systems,modules}.rs`, `bc-sim/src/tuning.rs` | Blows through thin armour reach systems about twice per part's life whatever the weapon (drones less), the same way every run; each system's levels do what their table says (sensors, locks, scram, leak, coughing thrusters, actuators that jam and let go); each module changes its stat, weighs what it weighs and goes with its part; damage control mends one damaged system at a time; faults and equipment launch and come home. |
| `bc-sim/tests/flight.rs` (anime rules), `bc-sim/tests/kit_ai.rs` (anime rules), `bc-client-core/tests/anime_predict.rs` | Drones fly by the real rules whatever the sector's. Under anime rules flying, turning on RCS and braking burn nothing, boost burns what it always has, an empty gauge still flies (at its plain cruise) and fills only once boost is let go, a holed tank refills slower and a failed one not at all, and pilots bear twice the G; the kit pilot lets go of a dry gauge until it's half full, and every frame still shows its kit; the owner's prediction keeps the gauge, and so the suit's mass and where it goes, with the server's from any snapshot, and by the real rules it wouldn't. |
| `bc-sim/tests/ion.rs`, `bc-sim/tests/propellant.rs`, `bc-client-core/tests/ion_predict.rs` | A purer grade multiplies the specific impulse, and the same burn costs less of it; the owner's snapshot carries the grade, and the client's stat sheet is the server's. An ion drive runs on the reactor (none on a scram, nor with the backpack gone): its share of the thrust burns nothing, a dry tank crawls on it, the anime gauge fills faster, and it takes half the reactor's regeneration flat out; the owner's prediction burns, crawls and stops on a scram as the server does. |
| `bc-sector/tests/netcode.rs` (failing systems) | A suit whose thrusters cough, whose tank leaks and whose pilot is hurt, carrying a thruster kit, a G-seat and a cargo rack, is predicted over the bad link to p99 under 0.1 mm. |
| `bc-econ/tests/wear.rs` | Faults come home with their parts and travel with them to the shelf (a faulted part isn't new); overhauls restore them from the stores; equipment fits one of a kind on its own part and comes off with it; the stat sheet follows what's fitted and broken; records from before load as they were; the colony deals in components and equipment, and opens their desks on an old exchange. |
| `bc-econ` tests (`tests/ledger.rs`) | Recipes, fitting and stripping, repairs and scrap, jobs on the clock, the exchange's matching, escrow and the colony's desk; a property test that no sequence of trades, cancels and colony drift makes or loses a credit or a kilogram. |
| `bc-server/tests/hangar.rs` | A real server under survival rules: a pilot starts in their bay, fabricates, fits, trades, launches, docks and comes home; a signed-in pilot's hangar outlives the server (`--data-dir`); a suit left out there is woken in, or towed home; a pilot who lost everything is advanced a worn Argo, and one waiting in the bay gets it the moment the half hour is up. |
| `bc-server/tests/sides.rs` | Over real WebTransport: an agent that asks for the Almagest flies for the Colonies, from the Colonies' spawn; its Welcome says so (its own world and its next Hello go by it), and an agent of the Colonies beside it sees it so. An agent asking for the Alliance flies for it. |
| `bc-client-core` walker tests | The first-person body stands, walks, runs into walls, jumps and falls from the catwalk; the guide walks from the airlock to every place in the bay and back. |
| `bc-sector/tests/netcode.rs` | Over a simulated 100 ms / 5%-loss link: prediction error and clock sync (in open flight, ramming and sliding round a rock, damaged, changing into Aquila and back every 3 s, striking and firing, and after a 1.5 s stall), and for the strikes the ticks flown ahead of any news too; a client that sends inputs only twice a second still has an accurate RTT and commands that arrive in time; and drawn like the browser at 60 and 144 Hz, an Altair sprinting and stopping never steps back along its flight, changes pace only as its acceleration does, and doesn't surge against the chase camera. |
| `bc-client-core/tests/arms.rs` | Seeded from any snapshot of a Lodestar striking, firing, launching salvos, opening fire in Full Salvo or changing form, the client's prediction keeps its arms in step with the server's (the strike, busy arms, the lunge) tick for tick, and flies to within millimetres of it. |
| `bc-sim/tests/transform.rs` | MODE folds Altair into Aquila and back over 24 ticks, weapons down (a charge is lost) and thrust cut; the bird cruises faster; the Orrery stays engaged; a bird that dies respawns as Altair. |
| `bc-server/tests/{echo,duel,oracle}.rs` | A real server over real WebTransport: echo; two agents find and fight each other; Jev advice reaches an Orrery pilot. |
| `bc-orrery/tests/jev_mock.rs` | Jev request contract, parsing, timeout, 429/529 breaker, garbage. |
| `bc-sim/benches/tick.rs` | Tick percentiles. |
| `e2e/tests/{spike,slice}.spec.ts` | The Bevy wasm client in Chromium: transport, then the full slice (autopilot flies, fights, sees agents and the Orrery futures; the server confirms hits and 0 hot-path allocations). |
| `e2e/tests/frames.spec.ts` | Each Lodestar in the browser against the server's drones: the autopilot flies its kit until the server's per-pilot counters (`/status`) and the client's (`window.__bc`) show it: Antares' Full Salvo and missiles, Algol jamming and reaping, Canopus's missiles and blades, Thuban's fang or flame, Altair out as Aquila and back. |
| `e2e/tests/gfx.spec.ts` | Every showcase scene renders cleanly, `lodestars` included (Full Salvo's salvo, the jammer, the blades and Pincer Strike, the fang at full reach, the flamethrower, Aquila), `surface` (an Argo walking on Fornax as it rolls, one kneeling asleep in the Aft Well, one landing on Hermit), and the hangar bay. |
| `e2e/tests/hangar.spec.ts` | Survival in the browser: the pilot comes in through the airlock (the bay's line and the dot on screen), walks to each terminal and uses it, fabricates and trades through the panels, boards at the hatch, launches through the bay doors into space (the line and the dot gone), presses Enter out by the bay ring, which opens the radio and asks the dock nothing, and docks home again. |
| `bc-sim` `colony` (`town`, `street`, `census`, `roads`) and `tests/{determinism,no_alloc}.rs` | The town's streets are clear to walk and drive, its buildings keep to their blocks, no car's path crosses another's or a pavement's people; the crowd and the traffic come round to the bit; the hashes are the same on native and wasm; nothing allocates. |
| `bc-server/tests/{town,town_wake,base,taken,watch,dispatch,brawl,life}.rs` | Over real WebTransport: down a lift and back, poses checked and relayed, what's taken out of the street seen by everyone near, the Watch's heat, units and fines, fights on foot, meals. |
| `e2e/tests/{town,base}.spec.ts` | The town and Bay Row in the browser: waking at Hub Gate, a car, a fare, the lift up, the bay's airlock out and back. |
| `bc-client-core` `life`, `life_mesh`, `figure` | The shader keeps the tag layout and slots; tags round-trip; lights follow the traffic (a queue brakes, the parked show nothing); a frame keeps to its tier's caps and reaches, clear of suits, borrowed walkers and pilots, the same every time; the nearest are picked, ties by id; pooled entities keep their cars and people. Vehicles fit their kinds' footprints with their wheels on the ground and their lamps at their ends; figures fit the walkers' radius in every baked frame; meshes are light and face out. The planted foot slides a third of the body's travel (it slid on ahead before the knee bent on the forward swing). |
| `bc-proto` `presence`, `bc-server` `plaza`, `bc-client-core` `plaza` and `figure` tests, `bc-server/tests/plaza.rs` | A pose goes round within half a step (14 B); 48 people fit one datagram; the bay's heartbeat carries only the tick; decoders never panic. The plaza takes walks, drops reordered poses, and doesn't pass on teleports, walls, another strip or a first pose away from Hub Gate; it shows only the strip and the near, and hides the silent. Clients draw people between the poses heard and hold them at the last; headings turn the short way. A figure is under 1,500 triangles and fits the walker's box; walking swings its legs. Over real WebTransport, two agents at Hub Gate see each other by name within 5 cm, a teleport isn't relayed, going back up removes a pilot, and the plaza keeps the clock within two ticks; riders are taken from beside a standing train's open doors to the next platform, and nobody boards a running train or stands outside its cars. |
| `e2e/tests/surface.spec.ts` | On the bodies in the browser, signed in: the lander autopilot flies to Fornax, lands in the Aft Well and hides; leaving parks the suit there, and coming back wakes in it, grounded and hidden; then, flown by hand, it wakes there again and lifts off, free past 40 m (`FLYING`). Throughout, no hot-path allocation, every snapshot fits, and every rider names a body the client knows. |
| `bc-client-core` tests (`nav`, `chart`, `sphere`) | The Lagrange points balance (the restricted three-body problem's pull vanishes at L1, L2, L3) and L4 and L5 make equilateral triangles in the Moon's plane, which holds the Sun; Earth and the Moon sit on one line through L1, within 2.3° of the sky's first survey. Courses run straight when the way is clear, and otherwise round the colony and the landmarks without coming near them (over, under and along the colony, round its end to the dock, through Hermit and Fornax, and 120 random pairs across the sector), never far longer than the crow's flight. The auto-nav, flown tick by tick against a real `Sim` as its client would, takes every playable frame on five trips (out of the dock round Fornax to its Aft Well, Fornax across the field to Hermit's KEYHOLE, from under the colony to a rock, Hermit home to the dock, a point high over the field), by both flight rules and through the full field, and arrives at rest every time without touching the hull, a landmark or a rock. Every place is named, found and arrived at in the open; the chart's camera zooms out to frame Earth-Moon space and back in to the sector, tracks a suit at speed to the metre, picks what's under the cursor and keeps labels apart. |
| `e2e/tests/chart.spec.ts` | The chart in the browser: open over the sector, out to Earth-Moon space and back, `]` to Fornax's Aft Well, a course set there (round the station), the auto-nav engaged and the chart closed; the suit flies itself and comes to rest over the well, and the hot path never allocates. Screenshots of each step in `e2e/artifacts/`. |
| `bc-sim/tests/surface.rs` | Suits on bodies: the grip catches a slow suit and lands it feet first on a rock, Hermit and Fornax, and nothing attaches without it (flight then is bit for bit the old `step_in`); fast, boosting or climbing suits aren't caught, and catch and release have hysteresis; roll-level turns the feet down and leaves the nose; walking keeps the stance round a rock, inner corners block, rounded edges don't, walls slide; running off a ledge lands running; a suit on Fornax rides it round a full spin-and-orbit period bit for bit; hops, lift-off, the sticky crouch, letting go with the surface's velocity, legless and Aquila suits; other bodies and the colony stay solid to a rider; aiming overhead; a shattered rock, sleeping and waking on a body, specials asleep, seized riders; riders go on the wire in their body's frame. Combat: free suits, chunks, shots and flame stop at landmarks; the colony no longer eats shots before suits; shots hit a rider and the hull shields one on the far side; a crater's rim stops a level shot; a rider's lag-compensated shot and blade start where it was seen; seekers drop parked and hidden suits; a blade digs the rock underfoot only aimed down, and can free the suit; spills land outside the body; drones hunt riders from above; the Orrery never predicts a grounded suit into its ground. Every test checks the invariants (I1–I7, I11) on every tick. |
| `bc-sim/tests/concealment.rs` | Parked suits power down after 8 s, or 60 s after a fight (by firing or by being hit), and never having fought isn't having fought; allies see parked and hidden suits; crouched still in a hide spot a suit goes dark in 3 s and is seen within 225 m; firing shows it for 5 s from the same tick; cold anywhere halves the signature; regrowth ignores distant sleepers but not one in the way; hidden sleepers are cleared for room last; a suit that slept hidden wakes hidden; what a pilot could park on is worked out once a tick. |
| `bc-sim` unit tests (`colony`), `bc-sim/tests/{determinism,no_alloc}.rs` | The decks' frames round-trip, walls are plumb, gravity is 1 g on the ring's floor and 0.4 g in the hub; its day comes round to the bit, opens in daylight on a fresh server and flows without jumps; the louvres keep to the ring's hole, clear of the spine, the spokes and the ring. |
| `bc-sim` unit tests (`bodies`, `content::landmarks`, `ground`, `world`, `math`) | Probes are exact on the surface and Lipschitz; bounds are lower bounds; traces match dense sampling (none misses anything 6 m thick); poses are periodic bit for bit and their point velocities match their motion, exactly zero on a still body; the landmarks are clear of everything else in the sector, within the surface-speed budget, their hide spots on bowl floors behind walls; 75 rocks of the default field are grippable; placement converges to within 1 cm on every body; the stance stays on its grid; the colony's sweep matches dense sampling and its spin is 1 g. |
| `bc-client-core/tests/{surface_predict,landmarks}.rs` | Seeded from every snapshot of a real Sim's suit catching, landing, walking, running, hopping, crouching, letting go, lifting off and digging itself free on a rock, Hermit and Fornax (and the Aft Well), the prediction keeps footing, body and stance exact and flies within 1 cm in the body's frame for 10 ticks ahead; it stops at a landmark where the server does. Unit tests: rock deaths are tick-stamped, riders interpolate in their body's frame and across a frame switch without a pop, a still rider stays glued and lives 300 ticks, an unknown body is dropped and counted, a frame switch is a correction and not a cut, the camera stays out of the body, the gait's planted feet don't slide on Fornax and roll onto their toes only as they push off, the landmarks' meshes lie on their surfaces, and the lander lands, walks and hides. |
| `bc-sector/tests/netcode.rs`, on the bodies | Over the same link, with real clients drawing at 60 and 144 Hz: prediction holds up walking and hopping on Fornax; the own rider is drawn within the clock's bound; landing and letting go blend without a cut; other riders are drawn where the server had them, and still ones stay glued through loss; a pilot hits a walking rider as often as a free one, and a rider shooting from Fornax hits what it saw; still riders yield bandwidth. |
| `bc-sector/tests/sleep_net.rs`, `bc-server/tests/hide.rs` | A rider that wakes keeps its grip until its pilot is heard from; under survival a suit parked in a hide spot is reported, and restored into a fresh sector exactly where it was, dark after 8 s. Through a real server: a hidden suit is put back at boot (in `/status` and the roster before anyone connects) and its pilot wakes in it, grounded and crouched within 1 cm of where it was, with its hold; a record saved for other landmarks (an older `LANDMARKS_VERSION`) is towed home; a restored sleeper destroyed isn't restored again, and one hunted comes back as its hunters left it; a restore answered too late is discarded; `/status` counts hidden sleepers and gives no positions. |
| `bc-model` tests | Every design stays within 2.6 m of its hit capsules (Aquila's own), no two frames share a mesh, every kit has the sockets it's drawn from, a suit of mixed parts takes each section's bones and sockets from its own frame, the cockpit's eye sees out past the suit it rides (nothing drawn inside the near plane or across the crosshair's 15°), and the triangle budgets; the cockpit keeps a clear box round the crosshair and its screens share one texture without stretching; the occlusion bake (open where nothing's near, shaded where pieces meet, and quick enough for startup). |

## Under abuse

Titanfall's servers were DDoSed out of the game for years (`PEERS.md`, "Staying up"). A flood of
packets is for the network in front of the server to stop: a host's scrubbing, anycast, a firewall's
rate limits on the UDP port. The server keeps a flood of connections or requests from crowding the
pilots out, and its limits are counted on `/status`.

- **Connections** (`bc-server` `net::admit`, in the accept loop):
  - With more than 32 handshakes under way, an address that hasn't proved it hears back is sent a
    QUIC Retry first. Spoofed sources never get a handshake, and until an address is validated
    QUIC sends it at most three times what it sent.
  - One address holds at most 8 connections, handshaking or open (`--per-address`): an IPv4
    address (mapped into IPv6 or not), or an IPv6 address's /64, which is what one subscriber is
    given. Loopback is excepted: the server's own agents connect from it.
  - At most 512 connections in all (`--max-connections`). Past either cap the attempt is refused.
  - QUIC's handshake and then WebTransport's must each finish within 5 s.
- **A session** (`net::game`, `net::session`):
  - Its control stream must open, and its Hello arrive, within 5 s each.
  - At most 128 sign-ins wait on a wallet at once, each for at most a minute (`Config::sign_wait`).
  - Control frames are at most 256 bytes and hangar frames 64 KiB, so a stream's buffer stays small.
  - Inputs and on-foot poses: 120 a second, in bursts of 240; past that they're dropped.
  - Hangar requests and respawns: 10 a second, in bursts of 40. Past that they're refused, and a
    session refused 200 times in a row is ended.
  - The radio: 5 lines in 10 s, 160 characters each.
  - A session in the sector that sends no input for a minute is ended (`Config::idle_timeout`).
- **The sector** is out of reach: its slots are leased (a session without one is refused at its
  Hello), and its queues are bounded, so a session can't make the tick allocate or wait.
- **Not covered here:** the HTTP server is the development one. Deployed, it goes behind a reverse
  proxy or a CDN with timeouts and its own limits.

## Scaling path

`SCALE.md` has the measurements (`cargo bench -p bc-sector --bench sector`), the bottlenecks in order
and the plan in full; this is the short form.

1. **One sector per server** (now). The server builds one sector and runs it on the thread `sector-0`,
   with its own rings and egress thread; the Welcome's sector is 1. Nothing in a sector is shared with
   another, so many per process (a thread each) is a matter of building more.
2. **Sector per process**, with a gateway that routes sessions by sector. Handoff moves the pilot
   record through the gateway when a transfer orbit completes. A suit hands off only flying free:
   bodies and their riders are sector-local ("Bodies and frames").
3. **TiDi.** When a sector's tick overruns, stretch wall-clock time per tick and publish `tidi_pct`
   (the header field already exists).
4. **Encoding off the sim thread.** Snapshot encoding is embarrassingly parallel per client: move it
   to worker threads that read a double-buffered world, if client counts demand it.
