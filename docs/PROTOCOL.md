# Before Colony wire protocol (v50)

Everything is little-endian and bit-packed LSB-first (`bc_proto::bits`). Datagrams are one QUIC
datagram each, at most `min(1100, connection max)` bytes, and never fragmented. The first 4 bits
of every datagram give the packet kind: `1` = input, `2` = snapshot.

v50 (from v49): the retired cylinder's city is off the wire (`docs/DECISIONS.md`, 2026-12-29). The
Welcome's COLONY, INTERIOR and STREET flags, the Hello's STREET, a snapshot's SPECTATOR and ON_FOOT flags
with their sections, a command's `act`, the body reference's kind 2 (the city) and the event extension's
sub-kind 3 (a training target hit) are gone, their numbers refused and not used again. A pose's strip (2
bits) is a floor (1: 0 the base's deck, 1 the ring's), its ride 2 bits (0 on foot, 1 driving a car, 2
knocked down), and its roll and jets are gone. On the hangar's messages, everything of the city's (its
lifts, desks, homes, trainers and the Proving Ground's board) went with it.

v49 (from v48): proximity voice (`bc_proto::voice`; the server's `voice`). Kind 5, Voice, both ways,
one Opus frame (opaque to the wire, at most 160 B) per datagram, in whole bytes: up, the kind and
flags (END: the last frame of a press of the talk key) in the first byte, then seq (u16) and the
payload's length (u8) and the payload (4 B + payload); down, the flags (END, and RADIO: over a
suit's radio, not through the air), then the talker (u16: through the air the plaza's id, their
session's; over the radio their suit's entity slot, never a session's id), seq, length and payload
(6 B + payload, at most 166 B). The server takes only one 20 ms Opus frame (its TOC byte, RFC 6716
§3.1) within the talker's own bucket (50 a second, 10 at once), and sends it on to whoever it
picked: the people on the talker's floor within 30 m on foot, the live suits within the talker's
frame's sensor range in space (none in the bay), at most 8 talkers a
listener, never an agent unless the server says so; nothing else of it, and nothing of the payload,
is kept or logged (`/status`'s `voice` counts).

v49, too: open space (`bc_sim::colony::reach`, the server's `--pvp`). The Welcome's flags
gain OPEN_SPACE (`1 << 7`, the space sector only): past the colony's reach, 5 km from the ring's
hull and the hub's drum, pilots of any side harm each other, and inside it none; without it, sides.
Nothing changes shape; both ends judge who is fair game by the same closed form.

v49, too: liveries (`docs/ROADMAP.md`, "Liveries"; `bc_sim::content::cosmetics`): a Roster
frame's flags take bit 6, PAINTED, and bit 7, DECAL, and after the flags come the suit's paint (2
bytes, `control::Livery::pack`: body, trim and accent 4 bits each, the eye 2) when PAINTED is set and
its decal's id (1 byte) when DECAL is: a suit nobody painted costs nothing more. The two bits are
the wire's alone (`ControlMsg::Roster`'s `look` carries them). The hangar takes `paint` {`paint`} and
the hangar view carries `cosmetics`, the bits of the cosmetics the pilot's wallet holds (the
server's read at sign-in) (below).

v47 (from v46): the Watch's heat is the server's (`docs/OPEN_CITY.md`, "Heat and the Watch";
`bc_sim::colony::watch`'s tables, the server's `watch`). A person in a plaza datagram takes 3 bits
more after their pose, their heat (0 to 5), which the server writes from the heat it holds: 15.25
bytes a person, at most 737 B for 48. A pose datagram is unchanged and carries no heat, and the
jets' 2 bits are a Markab's jets again (a client had sent its heat in them, up to 3). On the hangar's
messages, `fine` {`heat`} goes: `stopped` (no fields) is the client's word that one of the Watch's
cars has them, and the fine is of the server's level; `offence` {`what`} reports what only a
client sees, and `sighted` that one of its pursuing cars has it in sight; the server sends `heat`
and `incidents` (below). And the town's taken set (`docs/FREE_ROAM.md`, P2; the server's `street`):
`street` is no longer the town's whole list of people down but the districts round the pilot, each
whole when its version moves, with the kerbs emptied and the cars left about, and the traffic's
cars taken ring-wide; `take_parked`, `jack`, `leave_car` and `take_left` are the server's to check,
and the Watch hears of a car taken from them, so the client no longer reports one as an `offence`
(the server still takes the report) (below). And the Watch's units are the server's
(`docs/FREE_ROAM.md`, W1; `bc_sim::colony::watch::ANSWERS`, the server's `dispatch`), sent
out of its stations by road to its incidents and after whoever it wants, and they stop a wanted pilot
themselves, so the fine needs no `stopped` (still taken, and only ever costing the client that sends
it; nor does it need `sighted`: a unit near holds the heat). The server sends `units` (below).

v43 (from v42): the ring's town (`docs/FREE_ROAM.md`, T1; `colony::town`, `content::town::TOWN_VERSION`
1). Nothing on the wire changes shape, but the ring's deck now has the town standing on it, which both
ends' walkers and the server's pose check meet (`deck::solid`).

v42 (from v41): the bigger ring (`docs/FREE_ROAM.md`). Nothing on the wire changes shape, but what
both ends simulate does: the ring is 3 km in radius (its ceiling at 2.5 km) and 2 km wide, centred at
(−15,550, −4,200, 0) and turning once every 3,297 ticks; the docking hub's drum turns on its own
bearing once every 1,903 ticks (`colony::hub::hub_spin_angle`), and stays where it was in the world, so
the colony frame's x of the drum, the bays and the base's deck are 700 m lower (`content::base`,
`BASE_VERSION` 3); the docking hub landmark is the drum alone, and the spine and spokes are a fourth
landmark (`content::landmarks::SPOKES`, `LANDMARKS_VERSION` 3) turning with the ring.

v41 (from v40): the base's deck in the hub (`docs/RING.md`, "The base"). A pose's 2-bit strip code
takes 3 for the base's deck (`presence::BASE_DECK`), its `x` along the axis, `s` round the deck and
`h` up (`bc_sim::colony::deck::DeckPos`) in the same fields; a plaza datagram's header takes it too.
The hangar's JSON gains `enter_base` and `leave_base` and the place `base` (below). The test hall
stands by bay 1's airlock now, turned to face Bay Row (`content::base`, `BASE_VERSION` 2).

v40 (from v39): the First Colony is a ring (`docs/RING.md`). Nothing on the wire changes shape, but
what both ends simulate does, so they must agree: the colony is a ring 1 km in radius and 600 m wide,
centred at (−16,250, −4,200, 0) and turning once every 1,903 ticks; the docking hub landmark is its
drum, spine and spokes on the same centre; the pilots' bays are on the drum's forward face, 400 m
from the axis (0.4 g); and a lock-on's up is the sector's +Y (`bc_sim::world::up_at`).

(What each version before v40 changed is in this file's git history.)

## Quantization

| Quantity | Encoding |
|---|---|
| Entity position | 3 × 21 bits over ±32 768 m (3.1 cm steps) |
| Entity velocity | 3 × 14 bits over ±2 048 m/s (0.25 m/s) |
| Entity rotation | smallest-three: 2-bit index + 3 × 10 bits |
| Rider position (in its body's frame) | 3 × 15 bits over ±256 m on a rock, 3 × 17 bits over ±1 024 m on a landmark (1.5625 cm steps on each) |
| Rider velocity (over its body) | 3 × 10 bits, two's complement, in steps of 32/511 m/s (6.26 cm/s; zero is exact) |
| Own position, velocity, propellant, G-strain | raw `f32` (lossless: the client re-simulates from them) |
| Own rotation | smallest-three at 16 bits per component |
| Aim (input) | octahedral 2 × 16 bits (≈0.005°) |
| Probabilities | 7 bits |

## Client → server: `InputPacket`

| Field | Bits |
|---|---|
| kind (=1) | 4 |
| ack_stream (the stream of the datagrams acked; 0: none yet) | 8 |
| ack_seq (the newest datagram taken on it, mod 2¹⁶) | 16 |
| ack_bits (bit `i`: `ack_seq − 1 − i` taken too) | 32 |
| client_time_ms (echoed for RTT) | 16 |
| count − 1 | 2 |
| newest command's tick | 32 |
| `count` × `InputCmd` body, newest first (ticks descend by 1) | 108 each, 170 locked on, 16 more firing |

`InputCmd` body:

| Field | Bits |
|---|---|
| view delta (`tick·16 − view_tick_q4`, lag-comp view time in 1/16 ticks, saturating at 255) | 8 |
| aim (octahedral) | 32 |
| thrust x, y, z (`i8`, local frame: left, up, forward) | 24 |
| roll (`i8`) | 8 |
| buttons (below) | 16 |
| lock target (entity slot, 1023 = none) | 10 |
| shot_seq | 8 |
| locked on (a `LockOn` follows) | 1 |
| `LockOn`, when locked on: ref_vel (3 × 14, centred grid over ±2 048 m/s: 0.25 m/s steps, zero exact) | 42 |
| `LockOn`: up (octahedral, 2 × 10) | 20 |
| converging (a range follows) | 1 |
| converge: how far along the aim from the pilot's eye the crosshair's point is, in quarter metres | 16 |
| acting (a `FootAct` follows, v39) | 1 |

**Converging** (`bc_sim::aim`): a pilot's client says how far along the aim the first thing under
its crosshair is (the crosshair being the line from the frame's eye, `FrameSpec::eye`, along the
aim), on the commands that fire. The guns aim at that point, the shot's path crossing it whatever
the suit's own drift, within the arm's reach of the nose; without a range (agents), shots fly along
the aim. The server trusts the range as it trusts the aim: it decides nothing but where the pilot
was looking.

**Locked on** (`docs/LOCK.md`): flight assist holds the suit's velocity relative to `ref_vel` (the
target's, as the pilot sees it), reading the stick in axes levelled to `up` (the stick's up; its
forward the aim laid flat), and the suit rolls level with `up`. The server checks neither against
the target: the simulation caps `ref_vel` at the frame's boosted cruise, and that's all a lock-on
can ask for. A free suit only; on a body the grip's rules fly it. Shooter controls
(`bc_client_core::upright`, the default) send one with `ref_vel` zero and `up` the view's, so the
stick is read in the view's axes.

Buttons, by bit: 0 FIRE_PRIMARY, 1 FIRE_SECONDARY, 2 MELEE, 3 BOOST, 4 BRAKE, 5 FLIGHT_ASSIST*,
6 the Orrery*, 7 RCS_SHARP, 8 GRAB*, 9 STOW, 10 THROW, 11 JETTISON, 12 MODE* (the frame's mode: Aquila,
Eclipse), 13 SPECIAL (the frame's special attack: Full Salvo, Pincer Strike), 14 GRIP*
(land on a body near enough and slow enough, and keep hold of it; clear: let go), 15 BURST (a
burst step along the stick: it starts on the press, so a repeated command never steps again).
Starred bits are states.

`aim` is in the sector's frame, on a body or not. On its feet on a body, a suit reads `thrust` as
legs: x and z walk (Shift runs), and `thrust[1]` sets the stance and stays set: −64 or less
crouches, 32 or more stands, 100 or more (standing) hops, and anything between keeps the stance it
has, so a silent client stays crouched.

Four commands fit in 68 bytes (110 + 4 × 108 bits), or 99 locked on (110 + 4 × 170), and 107 at the
most (110 + 4 × 186). A client sending several
ticks at once sends overlapping windows two ticks apart, so each command is in two packets. States persist while a
client is silent (the server repeats its last command, keeping only FLIGHT_ASSIST, the Orrery, GRAB,
MODE and GRIP, and the lock-on for 30 ticks more); presses (STOW, THROW, JETTISON, MELEE, SPECIAL, BURST) act on the tick they first appear, and a
repeated command never fires.

Lag compensation reaches back at most 8 ticks. A view delta of 128 or more (8 ticks) resolves at
exactly `tick − 8`, so the 8-bit field's saturation at 15.9 ticks loses nothing.

## Server → client: snapshot

| Section | Content |
|---|---|
| header (140 bits) | kind=2, tick, seq (16), stream (8), ack_input_tick, input_health (i8), time_echo_ms, echo_hold_ms, tidi_pct, flags |
| own (1 + 814..834 bits) | slot, generation, frame, alive, pos, vel (f32), rot (16-bit), ang_vel, propellant (f32), g_strain (f32), heat, energy, ammo ×2, weapon_ready (4), charge, parts ×6, orrery_strain, orrery_mode, flags, systems (24), modules (20), the propellant's grade (2), scram (7, ticks), concussed (7, ticks), repairing (4: a system, 15 = none), repair left (7, ticks ÷ 8), respawn_in, the rack (8: 2 bits a consumable), a stim's clock (12, ticks), the fed condition (3: 0 fed, 1 well fed, 2 peckish, 3 hungry, 4 starving; v38), extra mass (kg, i18), cargo ×4 (kg, 13 bits each), credits (24), held chunk (10), lock target (10), lock progress (4), special timer (8, ticks), special charge (8, 255ths: 255 charged, or nothing to charge; ticks ÷ 4 of its cooldown before v25), arms (46, below), burst step (17, below), footing (2), cover (2), doom (5, steps of 3 ticks until a doomed suit's reactor goes, rounded up; 0: not doomed, v23; in steps since v24), impact (3, sixths of what the suit stands, v24), stagger (5, ticks left; 0: steady, v24), the designated target's impact (3, sixths; 7: staggered, v24), and on a body its body (6 or 12) and stance (8) (below) |
| The Orrery (1 + ≤200 bits) | source_jev, advice_age, threat_count, per threat {slot, 7 × p}, rec_target + p, rec_maneuver + p, threat_level + confidence, flanked, has_solution, solution (oct 2×12), hit_p |
| events | repeated `[1][event]`, closed by `[0]` |
| rocks | repeated `[1][rock]` (18 bits each), closed by `[0]` |
| missiles | repeated `[1][missile]` (119 bits each), closed by `[0]` |
| entities | repeated `[1][entity]` (whole: 195 or 212 bits; a delta: 30 to about 140), closed by `[0]` |
| objects | repeated `[1][object]` (12–232 bits each), closed by `[0]` |

The writer reserves room for every list terminator still owed before it writes a record, so a
snapshot is never cut off mid-list.

Header flags, by bit: 1 MORE (v37): a tick's datagram after its first, carrying more of the suits the
pilot sees and nothing else (no own state, no Orrery, and its event, rock, missile and object lists
empty). 0 and 2 are the retired city's, never set.

What fits, in the 8 800 bits of a 1 100-byte datagram: the fixed part is the header, the own state,
the Orrery's presence bit and the five lists' terminators.

| | Own flying free | Own on a rock (the largest) |
|---|---|---|
| Fixed | 947 bits | 967 bits |
| Free suits whole (1 + 212 bits each), nothing else | 36 | 36 |
| Suits on bodies whole (1 + 195 bits each), nothing else | 39 | 39 |
| Room kept for six of the largest objects (6 × 233 bits) | 30 free / 32 riders | 30 / 32 |
| With the Orrery on (+200 bits) | 35 / 38 | 35 / 38 |
| A 256-byte connection (2 048 bits) | 5 / 5 | 5 / 5 |
| Suits as deltas: at rest (1 + 30), moving (1 + about 90) | 96 (the most a snapshot lists) / about 86 | 96 / about 86 |

### Acks, deltas and parts

**Acks** (`bc_proto::ack`). Each snapshot datagram is numbered per client (`seq`, the low 16 bits of
the sector's count) on a stream: the sector in the top two bits (0 space), a
count of the client's seats there in the other six, never 0, so a pilot seated again, or flying
into the other sector, starts a stream the client can't take for the last. A client takes a
datagram if it is newer than every one it took on that stream, or on another stream and of a newer
tick (then what it held of the last stream is forgotten); a datagram is taken whole, or not at
all, and one that is not taken is not acked. Each input packet acks the newest taken and, as bits,
the 32 before it. The server retires what each acked datagram carried (events, Leave notices,
rocks, salvage and the suits' records), oldest first, ignoring any datagram older than one it
already retired: the client takes a stream's in order, so none can come after.

**Deltas** (`bc_proto::entity`). An entity record's bit after its slot says whether the rest is
whole (as in the table below) or a delta against an earlier record of the same suit the client
took: `back` (8 bits) says how many ticks before the snapshot's that record is. The client keeps
the last 16 records of each suit it took (by slot and tick); the server sends a delta only against
a record the client acked, of the suit's same life and body, fewer than 16 of the suit's records
ago, so the client still holds it, and the record whole otherwise. A delta carries, in integer
codes of the whole record's grids:

| Field | Bits |
|---|---|
| slot, delta (= 1), back | 10 + 1 + 8 |
| aloft (a rider only) | 1 |
| velocity: mode, then nothing (same), 3 × 5 or 3 × 9 differences, or the whole codes | 2 + 0 / 15 / 27 / 42 (30 a rider) |
| position: mode, then nothing, 3 × 6 or 3 × 12 differences from where the baseline is carried to by the mean of its velocity and this one (integers, alike on both ends), or the whole codes | 2 + 0 / 18 / 36 / 63 (45–63 a rider) |
| rotation: mode, then nothing, 3 × 5 or 3 × 8 differences (the same largest component), or whole | 2 + 0 / 15 / 24 / 32 |
| aim: mode, then nothing, 2 × 5 or 2 × 7 differences, or whole | 2 + 0 / 10 / 14 / 18 |
| flags: the same (1), or 0 and the 16 | 1 / 17 |
| parts: the same (1), or 0 and the 18 | 1 / 19 |

A suit at rest is 29 bits (30 a rider); one manoeuvring about 90. What the client rebuilds is to
the bit what the whole record would have said.

**Parts.** A pilot's tick is sent in up to three datagrams under a budget (`SectorConfig::rate`, by
default 64 KB/s, in a bucket that holds two ticks' worth). The first is the snapshot above; while
suits are left to send and the bucket holds a full datagram, the next carries MORE of them, down
the same priority order, as deltas too (each datagram is acked by itself). Spectators get one.
While the sector's ticks run hot it sends less: the budget and the suits listed shrink with its
pace (`docs/ARCHITECTURE.md`, "The pace"); nothing on the wire says so.

### Bodies and riders

A suit standing on a body, in its grip in the air, or parked on it is a *rider*, and is sent in the
body's frame. A body is named by a `BodyRef`: a 2-bit kind, then an id.

| Kind | Body | Id |
|---|---|---|
| 0 | a rock of the debris field | 10 bits (the rock's index) |
| 1 | a landmark (Fornax, Hermit: `bc_sim::content::landmarks`) | 4 bits (its index) |
| 3 | a pilot's bay on the colony's bay ring (v27, `bc_sim::colony::hub`): a suit launching rides its cradle | 7 bits (its number, 1–99) |

Two rules keep this cheap and exact:
- **Body poses never travel.** Rocks don't move, and come from the Welcome's field; a landmark's
  pose is a closed form in the integer tick, from compiled content. Client and server work out the same
  pose for the same tick, to the bit.
- **A rider is never sent without its body known.** Its rock is in the field (a shattered rock
  keeps its pose: the riders on it are let go a tick later, and the next snapshot sends them
  free), and its landmark is one of the first `landmarks` of the Welcome. A client drops a record that
  names any other.

A rider's sector pose is its body's at the snapshot's tick composed with its body-frame pose: the
position `P + R·local`, the rotation `R·rot`, the velocity the body's surface velocity there plus
`R·vel`.

Header notes:
- `input_health` is how many ticks of this client's input the server has buffered beyond the
  current tick.
- `time_echo_ms` is the `client_time_ms` of the newest input packet the server received.
- `echo_hold_ms` is how long the server held that packet before this snapshot. `255` means "255 ms
  or more": clients must not take an RTT sample from it.

Own-state notes:
- A part with any armour left encodes as at least 1/255: 0 means it is gone.
- The client flies its suit with the stat sheet it builds from the snapshot (`bc_sim::tuning`):
  the parts left, `systems` (2 bits a system, in `bc_sim::content::System` order: 0 working,
  1 damaged, 2 failed) and `modules` (4 bits a mount, in `bc_sim::content::modules::MOUNTS`
  order: 0 empty, else the module's code), and `grade` (what's in the tank: its specific impulse,
  `bc_sim::content::propellant`). The server builds the same one for the next tick from
  the same state, so prediction matches it, coughing main thrusters (their windows come from the
  tick and the slot) and a leaking tank included; and exactly `extra_mass_kg` (cargo, what's in
  hand, modules, less the parts shot off). Limb trim's authority is the one with the arms idle; busy
  arms take 0.6 of it, which the client works out tick by tick from the arms.
- `scram` and `concussed` count the ticks a scrammed reactor gives nothing and a concussed
  pilot's shots wander (the shooter's client draws its own shots wandering the same way).
- The arms record lets the client roll its suit's arms on from the snapshot as the server does
  (`bc_sim::arms`), so its prediction lunges, and turns with busy arms, on the same ticks:
  the strike under way (phase 2: none, windup, stroke, recovery; timer 5; mount 2, 3 being the
  special's melee move), ticks since a weapon fired or a strike began (3, saturating at 7), per
  mount (the loadout's three, then the special's) the ticks until it could fire or strike but
  for heat (6 bits each; 63 = not until something the client can't foresee changes: an arm shot
  off, energy or rounds run out), and each gun slot's missile salvo under way (rounds left, 3;
  ticks to the next, 2). Heat is the OVERHEAT flag, and the lockout after Full Salvo follows it.
- The burst step (`bc_sim::flight::Burst`), which the client rolls on from the snapshot as the
  server does: ticks of the step still to drive (4), ticks until another can start (6), the
  stick's direction at its press (3 × 2 bits: 0 back, 1 none, 2 forward on each axis; 3 is
  invalid), and whether BURST was held last tick (1), so a press is told from a held button.
- `weapon_ready` has a bit each for the primary, secondary, melee weapon and the frame's special.
- Footing (2 bits): 0 flying free, 1 on its feet (or knees) on a body, 2 in a body's grip in the
  air; 3 is invalid. Unless it is 0, the body's `BodyRef` follows (2 bits of kind: 0 a rock and
  its 10-bit index, 1 a landmark and its 4-bit index, 3 a pilot's bay on the
  bay ring and its 7-bit number, `bc_sim::colony::hub`), then the stance: how high the
  suit's origin rides over the surface, in sixteenths of a metre (96 crouched to 146 standing).
  Then the position, velocity, rotation and angular velocity above are in the body's frame (the
  velocity over the body), so the client re-runs exactly what the server moves; it composes them
  with the body's pose at the snapshot's tick for the sector's frame.
- Cover (2 bits): 0 exposed, 1 settling (crouched still for under 3 s, or shown by firing or a
  hit), 2 cold (settled out of a hide spot: half the signature), 3 hidden (off enemies' sensors).
- Flags: BOOSTING, BLACKOUT, OVERHEAT, CHARGING, SABER_ACTIVE, ORRERY_CAPABLE, FLIGHT_ASSIST,
  LOCKED_ON, DOCKED (in the colony's dock), LUNGE (saber windup and swing: the flight model's
  lunge), SPECIAL_ACTIVE (the jammer is on, a melee move is out), TRANSFORMING (the special
  timer counts the change of form down),
  LOCK_ACQUIRED (your missile lock), MISSILE_LOCK (someone's missile lock is on you),
  MISSILE_INCOMING (a guided missile is tracking you), PARKABLE (you're on your feet on a body, or
  resting against a rock or a landmark, slowly enough to park: a signed-in pilot who leaves now
  stays parked there).
- Charge is the primary's, as a fraction: the heavy beam rifle's charge, or on a weapon with a charged
  shot (the beam rifle) how long its trigger has been held, from the press to a full charge (1:
  let go and the charged shot, weapon kind 19, leaves). CHARGING, here and on the entity, is the
  the heavy beam rifle charging or a charged shot held past its tap.
- The lock target is the designation the server accepted: alive, hostile and on your sensors.
  Lock progress counts 0–15 toward a missile lock on it; LOCK_ACQUIRED says it's there.
  LOCKED_ON ignores locks by suits you can't see (a jamming suit's lock goes unnoticed).
- The special timer counts ticks: of a change of form, of Full Salvo, or of the break until the
  Eclipse hides the suit again.

Entity record, by kind:

| Field | Flying free | On a rock | On a landmark |
|---|---|---|---|
| slot 10, delta 1 (= 0), generation 2, frame 4, faction 3, pilot kind 2 | 22 | 22 | 22 |
| attached | 1 (= 0) | 1 | 1 |
| `BodyRef` | | 2 + 10 | 2 + 4 |
| aloft (in the body's grip, not on its feet) | | 1 | 1 |
| position | 63 (sector) | 45 (body frame) | 51 (body frame) |
| rotation | 32 (sector) | 32 (body frame) | 32 (body frame) |
| velocity | 42 (sector) | 30 (over the body) | 30 (over the body) |
| aim (sector) | 18 | 18 | 18 |
| flags | 16 | 16 | 16 |
| 6 part-armour buckets (3 bits each, 0–7) | 18 | 18 | 18 |
| **total** | **212** | **195** | **195** |

How high a rider stands isn't sent: the surface under it says (`Shape::probe`). A parked suit is
sent at rest on its body (velocity 0), ASLEEP. A rider standing still (stick idle, not turning,
not fighting) or parked is sent a tenth as often as a moving one at the same range: its record
says the same thing every time but for its flags and parts.
FIRING_PRIMARY and FIRING_SECONDARY say the slot fired in the last 4 ticks: clients draw a
stream weapon's tracers from them (its shots send no BeamSpawn), and a flamethrower's flag is set
while it's lit. SABER says a melee strike is out. The last two flags are SPECIAL (the frame's
special is engaged; a jamming suit shows it only to its allies, and its enemies' sensors lose it
past 150 m) and MELEE_ALT (the melee strike
under way comes from a ranged slot, the Talon). ASLEEP says its pilot is offline, asleep in
the cockpit. SPARKING, SMOKING and VENTING say a system inside it is damaged, one has failed, and
its tank is holed.

Missile record: pool id (10), generation (2), weapon kind (5), guided, targets you, friendly (1
each), position (63, the entity grid), velocity (3 × 12 bits over ±4 096 m/s). A snapshot lists at
most 12, those tracking the receiving pilot first, then the nearest within 5 km; clients
extrapolate between snapshots.

Events carry a 3-bit kind and an 8-bit age (ticks before the snapshot):

| Kind | Event | Payload |
|---|---|---|
| 0 | BeamSpawn | id, shooter, weapon, shot_seq, origin, velocity (direction + speed) |
| 1 | Hit | id, target, part, shooter, weapon, damage fraction |
| 2 | Kill | id, victim, killer, weapon (5 bits: the breaching blow's kind plus one, 0 none; v28), hulk (the chunk its wreck became, 1023 = none) |
| 3 | Leave | slot: left your sensors (idempotent, no id) |
| 4 | Clash | id, a, b |
| 5 | Seizure | id, pilot, active |
| 6 | Detach | id, from_hulk, source (suit slot, or hulk chunk), part, chunk (the limb) |
| 7 | extension | 3-bit sub-kind: 0 = RockBreak {id, rock, by}; 1 = MissileBurst {id, missile id, position, cause (3 bits: hit, proximity, expired, blocked, shot down (v28))}; 2 = SystemHit {id, target (entity slot), system (4), level (2)}: a blow reached a system inside a suit; 3 = none (refused; v50); 4 = Doomed {id, suit}: its torso breached, its reactor going (v23); 5 = Eject {id, suit, position, velocity (3 × 14 bits over ±2 048 m/s)}: its pilot's capsule thrown clear (v23); 6 = Blast {id, suit, position}: a doomed suit blown up by its pilot, the damage arriving as Hits by weapon 20, the reactor (v23); 7 = the second extension (v24), a 4-bit sub-kind: 0 = Staggered {id, suit}: its attitude control overwhelmed, for `STAGGER_TICKS` (30) from the event's tick; 1–15 reserved |

Events repeat in every snapshot until the client acks one that carried them. `id` (the low 16 bits
of the event sequence) lets clients de-duplicate the repeats.

Rock record: id (10), destroyed (1), structure left in eighths (3), ore left in sixteenths (4). The
field itself comes from the Welcome's seed; only rocks whose state changed are sent, each until
acked.

Object record: a 2-bit kind, the chunk id (10), then:

| Kind | Payload |
|---|---|
| 0 Gone | nothing: forget the chunk (it's gone, or out of range) |
| 1 Free | generation (2), chunk, segment: age (16 bits of ticks), position (63), velocity (42), rotation (32), spin (3 × 10 bits over ±4 rad/s) |
| 2 Held | generation (2), chunk, holder slot (10), right hand (1), rotation relative to the holder (29), when it was grabbed (16 bits of age) |

Chunk: class (2 bits: ore, limb, hulk), then ore kind (2), or frame (4), faction (3, for the
livery) and part (3), or frame (4), faction (3) and a mask of parts still on it (6); a seed (8);
mass in 10 kg steps (12). A free chunk moves on
its segment: `pos(t) = pos + vel · (t − t0)·DT`, spinning at `spin`. The server moves chunks on
exactly the quantized segment it sends, so clients evaluating it at the same tick get the same
answer to the bit.

## The colony's people: pose and plaza datagrams

Pilots on foot in the colony, on the base's deck in the hub or in the ring's town, are relayed by their
session tasks, off the sector's tick (`bc_proto::presence`; the server's `plaza`). A pose is on a floor, in
the deck's own coordinates (`bc_sim::colony::deck::DeckPos`): `x` along the axis (22 bits), `s` round the
deck (19 bits), `h` up (15 bits over −8–248 m), all in 7.8 mm steps, the two swapped between their fields on
the ring's floor, which is longer round than across; the walker's yaw (10 bits), pitch (8 bits over ±90°),
speed over the ground (6 bits, 0.2 m/s steps to 12.6), GROUNDED, RUNNING and STRIKING, and their ride (2
bits: 0 on foot, 1 driving a car, 2 knocked down, the server's word alone): 85 bits in all.

| Datagram | Content | Size |
|---|---|---|
| kind 3, Pose (client → server, 15 Hz on a deck) | kind (4), seq (u16), floor (1: 0 the base's deck, 1 the ring's), the pose (85) | 14 B |
| kind 4, Plaza (server → client: 10 Hz on a deck, 2 Hz in the bay) | kind (4), the sector's tick (u32), on a deck (1), floor (1), then until the bits run out: per person their session's id (16), how long before the tick their pose was heard (6 bits, 10 ms steps), the pose (85) and their heat (3: 0 to 5, the server's; v47) | 4.75 B + 13.75 B a person, at most 48 (665 B) |
| kind 5, Voice (both ways, 50 Hz while talking; v49) | up: kind (4), flags (4: END), seq (u16), length (u8), the Opus frame; down: kind (4), flags (4: END, RADIO), the talker (u16), seq, length, the frame | up 4 B, down 6 B, + the frame (at most 160 B) |

A pose is taken only if it could be: on the pilot's floor, out of the walls
(`bc_sim::colony::deck::solid`), no further from the last one taken than 13.5 m/s (45.5 driving) over the
reach banked and 2 m allow (the time since the last pose earns reach, a move spends it, and up to 2 s of
it is carried to the next: a slow page's walk, sent late and then at once, passes; a teleport doesn't),
the first within 150 m of where they came in, and newer (`seq`) than the last. Anything else isn't passed
on (`/status` counts them). Each pilot is sent the people on their floor within 1.5 km of them, heard from
in the last 5 s, nearest first; their names come once each on the control stream (`people`). The plaza's
tick keeps a client's clock (and the colony's day) when none of the pilot's own snapshots come: in the bay
and on a deck.

## Control stream

Frames are `[u16 LE payload length][u8 tag][payload]`, byte-aligned, at most 256 bytes with the
prefix, except the hangar's (tag 11), which may carry up to 64 KiB.

| Tag | Message | Direction |
|---|---|---|
| 1 | Hello {version, pilot kind, frame, faction, name ≤ 16 B, flags (1 SIGN_IN, 2 RESUME), resume token (32 B, only with RESUME)} | client → server (first frame) |
| 2 | Welcome {version, client slot, tick, tick_hz, sector, orrery_allowed, max_datagram, field_seed, field_rocks, flags (1 SIGNED_IN, 2 WOKE, 4 SURVIVAL, 8 ANIME, 128 OPEN_SPACE), landmarks (u8), faction (u8: the side flown for)} | server → client (again on moving between sectors) |
| 3 | Reject {reason: 1 version, 2 full, 3 bad hello, 4 frame not allowed, 5 sign-in failed, 6 sign-in required, 7 resume token expired, 8 no signature in time, 9 taken over} | server → client |
| 4 | Roster {entity slot, pilot kind, name (empty = left), flags (1 VERIFIED, 2 ASLEEP, bits 2-4 the suit's weathering 0-7, 32 PILL, 64 PAINTED, 128 DECAL), then its paint (u16, when PAINTED) and its decal's id (u8, when DECAL) (v49)} | server → client |
| 5 | Respawn {frame} | client → server |
| 6 | Bye {reason: 0 leaving, 1 taken over, 2 idle, 3 shutdown} | either |
| 7 | Challenge {nonce (32 B), issued_at (u64, Unix seconds), domain (u8 length + ASCII, ≤ 64 B)} | server → client |
| 8 | Auth {address (20 B), signature (65 B: r, s, v)} | client → server |
| 9 | Token {resume token (32 B)} | server → client |
| 10 | Notice {code: 1 your sleeping suit was destroyed, 2 your sleeping suit is gone; name ≤ 16 B (who, for 1)} | server → client |
| 11 | Hangar {JSON, `bc_econ::wire`: a Request up, an Update down} | either (survival rules; the radio's `say` and `said` under any) |

Pilots claiming to be a server-side drone are downgraded to `Agent`. The side is the server's
to say: the Almagest is the drones' own, so a claim to it flies for the Colonies, as every human pilot
does; an agent asking for the Alliance flies for it. The Welcome's `faction` is the side flown for,
and a client takes its friends and foes from it, not from what its Hello asked.

A Hello is read version first: one from another protocol version answers `Reject {version}` even
if the rest of it (a frame this build doesn't know) would not parse.

### Signing in

Guests (and agents) send a Hello with no flags and get their Welcome straight away. A pilot with a
wallet sets SIGN_IN:

1. The server answers with a Challenge: a fresh random nonce, the time, and its domain (the host
   the page was served from, `--siwe-domain`).
2. Both sides build the same EIP-4361 ("Sign-In with Ethereum") text from it with
   `bc_auth::siwe_message`: the Elo Pros launcher's `prove` text for `before-colony` on chain 4663,
   byte for byte (Gates signs the same, with its own name). It says it authorises nothing and moves
   no funds. The wallet signs it with `personal_sign`, and the client sends the address and
   signature in an Auth.
3. The server recovers the signer from the signature, over that text or the one pilots signed
   before it (`bc_auth::legacy_message`, chain 1), so a page and a server deployed apart still
   sign in. If it isn't the address, or the Auth takes longer than a minute, the session is
   rejected (5 or 8).
4. Welcome (with SIGNED_IN), then a Token.

A Token lets the pilot reconnect without signing again: a later Hello sets RESUME and carries it
instead of SIGN_IN. Each token works once (the session that redeems it gets a new one), and lasts
15 minutes after its session ends. An unknown or expired token is rejected with 7, and one replaced
since by the same pilot signing in elsewhere with 9 (it's remembered as long as it would have
lasted). A player who pressed LAUNCH is then signed in afresh; a client redialing by itself stops
and says which it was.

One session per wallet: signing in (or resuming) while another session flies the same pilot sends
that one `Bye {taken over}` and waits for it to go. A client told it was taken over doesn't
redial, so two windows don't fight over one pilot; one whose link dropped before it heard hears it
(Reject 9) as it redials.

The server logs addresses shortened (`0x1234…abcd`), and never signatures or tokens.

`--require-auth` turns guests (human ones) away with Reject 6.

### Leaving and coming back

A signed-in pilot's suit outlives the session: when it ends (a Bye, the link dropping, or a
minute without input, which the server ends with `Bye {idle}`), the suit stays in the sector,
asleep. Everyone's roster shows it with ASLEEP (and snapshots with the entity flag). The pilot's
next session wakes in it: the Welcome sets WOKE. If it's gone, the pilot starts in a new suit and a
Notice says why: destroyed while they slept (and by whom), or lost (cleared to make room, or the
server restarted). A suit that was already a wreck is simply gone. Guests' suits go when they do.
Inside the colony nothing sleeps: the colony's tugs bring a suit flown there home to its bay
(below, "Survival: the hangar's messages").

Under survival rules, a suit left on its feet in a landmark's hide spot outlives a restart: the
server puts it back, asleep, before anyone connects, and its pilot wakes in it as above (WOKE).
Its roster entry, ASLEEP, is there from the start.

A suit woken on a body (or put down on one) holds its grip until its client's first command
arrives: until then the server flies the input it left the suit with, GRIP set. A client should
send GRIP from its first command on, for a suit whose own state is on a body, or the suit lets go.

### Survival: the hangar's messages

Under survival rules (the Welcome sets SURVIVAL) a pilot starts in their hangar bay, not in the
sector: they get no snapshots until they launch. The hangar talks in JSON on the control stream
(tag 11), readable by people and agents alike; `bc_econ::wire` defines it. Every message is an
object tagged by `"t"`.

Client → server (`Request`):

| `t` | Fields | Does |
|---|---|---|
| `craft` | `item`, `batches` | queue batches of what makes `item` at its station |
| `cancel_job` | `station` (`fabricator`, `foundry`), `index` | cancel a queued job (what's not started comes back) |
| `fit` | `item` | fit a part or weapon from the stores (a torso into an empty bay starts a suit) |
| `strip` | `slot`: `{"kind": "part", "part": …}`, `{"kind": "mount", "mount": 0–2}` or `{"kind": "module", "module": 0–4}` | take it off into the stores (a part takes its equipment with it, and carries its faults) |
| `dismantle` | | strip the suit bare |
| `repair` | `part` (optional: all) | repair armour as far as the stores allow |
| `overhaul` | `part` (optional: all) | restore damaged and failed systems as far as the stores allow |
| `scrap` | `item` | melt one down for half its materials |
| `fuel` | `grade` (`standard`, `refined`, `ultra`) | fill the suit's tank with that grade from the stores (what it has of another is pumped back to the stores first; a launch tops up from the suit's own grade) |
| `paint` | `paint` {`body`, `trim`, `accent` (paint slugs), `eye` (a glow's), `decal` (a decal's, or `none`; left out: none)} | in the bay, the suit standing there: paint it, paid from the bay's credits for each thing that changes (`livery::PAINT_CR`). A paint, glow or decal that comes with a cosmetic needs the pilot's wallet to hold it (the server's read). Refused with a `note` otherwise; the hangar answers (v49) |
| `order` | `item`, `side` (`buy`, `sell`), `price`, `qty`, `rest` | a limit order on the exchange; `rest: true` leaves what doesn't fill on the book |
| `cancel_order` | `id` | |
| `watch` | `item` (or `null`) | send that item's book and history as they change |
| `launch` | | board and launch the suit in the bay |
| `dock` | | take the suit home (at rest inside the dock) |
| `enter_town` | | ride a spoke's lift down from the bay to the ring's town, Hub Gate's square (survival, the pilot in their bay) |
| `leave_town` | | ride a spoke's lift back up to the bay (from its door) |
| `enter_base` | | out through the bay's airlock onto Bay Row, the base's deck (survival, the pilot in their bay) |
| `leave_base` | | back in through the bay's airlock (from its doorstep: the plaza's last pose within 6 m of it) |
| `watch_board` | `on` | send the Charter Board (`charter`) as it changes, or stop |
| `post` | `item`, `qty`, `reward`, `hours` (1–72) | post a supply contract; the reward goes into escrow |
| `withdraw` | `id` | take one's own contract down (what it hasn't paid comes back) |
| `deliver` | `id`, `qty` | deliver to a supply contract from the stores, paid pro rata on the spot |
| `take_patrol` · `drop_patrol` | `id` | take a militia patrol (one at a time), or give it up (anywhere) |
| `contribute` | `work` (`second_foundry`, `militia_hangar`), `item`, `qty` | deliver to one of the colony's great works |
| `sign` | | sign the charter (the vote open, and the pilot of standing) |
| `ace_terms` | `salvage` | the Most Wanted: take an ace's bounty as the rights to its wreck (`true`: the tugs bring it home; only with standing, unless already on those terms) or as pay (`false`, the default) |
| `eat` | `dish` (`ration_bar`, `orchard_plate`, `breakfast`, `noodles`, `fish_supper`) | a dish from the colony's staff, paid for from the bay's credits (`bc_econ::food::Dish::price`; the money leaves the economy) and answered with a `note` (`NOODLE BOWL · 25 CR · FED`) and a `body`. Refused short of the price (`a noodle bowl is 25 cr`), in flight (`you can't eat in the cockpit`), or when more than half of it wouldn't fit (`you couldn't eat another bite`) |
| `use_kit` | `kit` (`patch_kit`, `coolant`, `chaff`, `stim`) | in flight: use one from the suit's rack (the hotbar; nothing answers, the own state shows it) |
| `eject` | `destruct` (default false) | in flight, under any rules: eject from the suit, or (`destruct`, doomed) blow it up aboard. Nothing answers but the loss (`sortie`, and under survival the tugs' `news` on the wreck 45 s on) |
| `say` | `text` | a line on the colony's radio, to everyone connected, under any rules: control characters stripped, whitespace made single spaces, cut to 160 characters; at most 5 lines in 10 s (more get a refusing `note`). Never logged; `/status` counts them (`radio_lines`) |
| `stopped` | | in the ring's town: one of the Watch's cars has the pilot stopped at its side. The fine of the heat the server holds (150 × level² cr) is paid from the bay, as much as there is (with less, all of it, and `place: hangar`), the heat cleared (`heat`) and their incident over; a `note` answers. Nothing on them, or not in the town: refused (v47). The server's own units stop a pilot the same way without it (`units`, below); a client needn't send it |
| `offence` | `what` (`took_a_car`, `jacked`, `took_the_watchs`, `knock`) | in the ring's town: what only the client saw the pilot do. It can only add heat: the same one is taken at most once a second, any other offence's slug is ignored (a hit and reckless driving are the server's to see), and the server judges whether the Watch saw it (a car taken in sight of one of its cars on their beats is worse). Nothing answers but `heat` (v47) |
| `sighted` | | in the ring's town: one of the Watch's cars after the pilot (the client's) has them in sight, so their heat doesn't cool; taken at most once a second, and it never adds or takes heat (v47) |
| `take_parked` | `kerb` (`colony::street::kerb`: `(column << 1 \| aft) << 16 \| bay`) | in the ring's town, on foot within 8 m of the car parked in that bay: take it. Refused with a `note` if there's none, it's further off, or it's gone from its kerb already. Taken, the kerb is empty for everyone near (`street`), and it's `took_a_car` to the Watch (worse in sight of one of its cars). Nothing else answers (v47) |
| `jack` | `car` (`colony::street::Car::id`: `lane << 16 \| place`) | in the ring's town, on foot: take that car of the traffic from its driver, if its lane runs within 4.5 m across of the pilot and its place in it is no more than 8 m short of them and no more than `street::PATIENCE` + 60 m (960 m) past them the way it runs (a car held back for them falls behind its place), and nobody has it already. Gone from the traffic for everyone in the town; `jacked` to the Watch (`took_the_watchs` for one of its own) (v47) |
| `leave_car` | `x_cm`, `s_cm` (its middle on the ring's floor, cm), `yaw_mrad` (the way it faces, mrad) | in the ring's town, out of the car the server has them holding (taken by one of these): left there for anyone, within 15 m of where the plaza has them. Refused with a `note` otherwise. A pilot holding a car who rides a lift up or goes leaves it where they last were at its wheel (v47) |
| `take_left` | `id` (a `street` car left about's) | in the ring's town, on foot within 8 m of it: take it (another pilot's: `took_a_car` to the Watch). Gone for everyone near (v47) |

Items are slugs: `ore.nickel_iron`, `mat.steel`, `mat.components`, `mat.propellant` (and the
purer grades `mat.propellant_refined`, `mat.propellant_ultra`), `part.argo.torso`,
`weapon.beam_rifle`, `module.g_seat`. Parts are
`head`, `torso`, `arm_l`, `arm_r`, `legs`, `backpack`. Prices are credits a tonne for ores and
materials (quantities in kg), credits a piece for everything else.

Server → client (`Update`): `place` {`place`: `hangar`, `space`, `base` or `town`, `bay`}; `hangar` (credits,
stock, parts with their condition, the bay: `empty`, `docked` or `out` with the suit, the job
queues with their time left); `market` (every item's bid, ask, last and volume, the pilot's
orders, the fee); `book` {`depth`, `history`}; `note` {`text`, `ok`} answering a request (or
news: a job done, an order filled); `sortie` {`outcome`: `docked`, `lost`, `recovered`, `text`, and docked or lost its `debrief` {`lines`:
[{`what`, `cr`}]}: the sortie's payout sheet, credits earned positive and spent negative; the
Charter Board's pay for the sortie is among the earnings, before the costs: `PATROL #3` for a
patrol flown, `ACE LYRA` for an ace's bounty};
`news` {`text`} (a pilot's arrival, the Charter Board's advance, word kept for a pilot while
they were away; the colony's announcements); `people` {`people`: [{`id`,
`name`}]} (on a deck: the names of people seen there for the first time, by the slot the plaza's
datagrams use); `charter` (the Charter Board, while watched: the era, the contracts with their
`task` (`{"kind": "supply", "item", "qty", "delivered"}` or `{"kind": "patrol", "bounty",
"earned"}`), reward, paid and seconds left, the great works with what each needs and has, their
top contributors, the pilot's standing and the charter's signatures; and the Most Wanted:
`wanted` [{`ace`, `name`, `bounty`, `out` (flying among the drones now), `last` {`by`, `at`, unix
seconds} (who downed it last; absent: nobody)}], `ladder` [[name, aces downed]] most first, the
pilot's own `mine_aces` and their terms, `salvage_terms`; watched or not, a `charter` is also sent after a sortie that counted toward the pilot's patrol and
after an ace the pilot downed); `said` {`from`, `text`} (a line
on the colony's radio, the speaker's own included,
from the moment the pilot was welcomed, in the order the server heard them); `body`
{`fed` (`well_fed`, `fed`, `peckish`, `hungry` or `starving`), `food_s`, `well_fed_s`} (the pilot's
body, `docs/LIFE.md`: how fed they are, and the seconds awake the food in them, and its glow, last;
sent on entering, after a meal, when the condition changes, and each minute on foot); `heat`
{`level` (0 to 5), `cause` (an offence's slug: what raised it last; absent when it's nothing)} (how
much the Watch wants the pilot, the server's, whenever it changes; v47); `incidents` {`incidents`:
[{`id`, `x`, `s` (on the ring's floor), `level`, `cause`, `at`, `until` (sector ticks), `offender`
(their session's id, as the plaza names people; 0: nobody's)}]} (to everyone down in the ring's
town, whenever the list changes: one live incident an offender, raised as their heat rises, over
60 s + 30 s a level after its last rise or when they're stopped; v47). One raised to level 3 or
more is also `news` to every pilot (`THE WATCH WANTS MAREN · SOMEBODY RUN DOWN IN TOWER HILL ·
◆◆◆`); `street` {`near`: [three districts, 0 to 11: the one before the pilot's, theirs (by where
the plaza has them) and the one after], `districts`: [{`district`, `version`, `down`: [{`id` (a
`colony::street` person), `x`, `s`, `yaw`, `until` (the tick they get up at), `away` (a fare in a
pilot's car, not lying there)}], `kerbs`: [kerb ids whose cars are gone], `left`: [{`id`, `x`, `s`,
`yaw`, `kerb` or `car` (where it came from: its look is that one's), `by` (who left it: their
session's id), `at` (the tick)}]}] (each district whole; the empty lists absent), `lanes`: [the
traffic's car ids taken, anywhere round the ring] (absent: as last sent)} (the ring's town's taken
set, down in it: a district round the pilot is sent when its version moves or they come near it,
and a client forgets any district not in `near`; `lanes` whenever they change. Each district holds
at most 24 people down or away, 32 kerbs, 16 of the traffic's cars and 16 cars left about, the
oldest letting go to make room. A car left about goes once it has stood two minutes out of every
pilot's sight (1 km), and its kerb has its car again, or the traffic its car, once that place is
out of sight too; v47).
`units` {`units`: [{`id` (the unit's number, the same while the server runs; its station is
`id` / 7), `kind` (`car` or `hound`), `x`, `s` (on the ring's floor), `heading` (the walker's yaw:
0 faces −s), `state` (`driving`: to an incident or after a wanted pilot; `cordon`: holding one round
an incident; `returning`: back to its station, where it's free again)}]} (the Watch's units out
within 1,200 m of the pilot down in the ring's town, nearest first, at most 24, about three times a
second while any are, and once more, empty, when none are left; v47). Each level sends what
`bc_sim::colony::watch::ANSWERS` says (level 1: a car and a hound from the nearest station by road;
level 5: six of each from the four nearest), at a share of a car's 17 m/s or a hound's 22 m/s, to
places round the incident at the level's cordon (30 m to 100 m), held for its time (30 s to 90 s).
Those sent after a pilot find the way to their last pose again every 1.5 s; held under 2.5 m/s with
one within its reach (a car's 10 m, a hound's 14 m) for 2.5 s, or with one within 80 m for 8 s and
the walk over at 4 m/s, the pilot is stopped: the fine as for `stopped`, and a `note`. While one is
within 90 m of them their heat doesn't cool. A suit (in the bay, or out) carries
`faults`, a map from system slug to `damaged` or `failed` (absent when everything works), and
`modules`, its five equipment mounts' slugs (or `null`), and `grade`, its propellant's (absent:
`standard`); a part on the shelf carries its own `faults`.
The server sends the hangar and the market whenever they change, the market and the board at most
every 2 s. The board's notices (a great work finished, the vote open, an era begun, one of
the Almagest's aces out or downed) come to every pilot as `news`, wherever they are.

The Almagest's aces (`DESIGN.md`, "Aces: the Most Wanted"): the ace out among the drones is on the
roster (`Roster`, pilot kind 2, a drone) by its callsign while its suit is in the sector,
downed too until its slot is let go; then the roster forgets it. The pilot who downs one hears
`news` at once: the Charter Board's pay; or under salvage terms that the tugs are going out for its wreck, and 45 s on the `news`
of what they brought home (as for a pilot's own wreck after ejecting; already out for that, the
bounty is paid instead). Paid or claimed, a `charter` (`mine_aces`) comes just before
that first `news`.

A launch puts the suit in the sector in its pilot's bay (the pilot's slot and the Welcome stay the
same; snapshots start), riding the bay's catapult cradle in its door (footing 1 on body kind 3, the
bay's number `slot % 99 + 1`, as `place`'s `bay` says) until the client lets go of the grip, which
throws it out of the door; and `place` says `space`. Docking answers with a `sortie` and
`place: hangar`, or a refusing `note`. A suit destroyed out there sends `sortie: lost` at once and
`place: hangar` once the wreck clears.

On foot in the colony: `enter_base` answers `place: base` (out on Bay Row) and `leave_base` `place: hangar`,
or a refusing `note` away from the pilot's own airlock; `enter_town` answers `place: town` and `leave_town`
`place: hangar`. The hangar and the market keep coming on a deck, and `launch` is refused there. The base
and the town are compiled content (`content::base::BASE_VERSION`, `content::town::TOWN_VERSION`), the same on
every client and the server, so any change to them bumps the protocol version. Walking is the client's own,
as in the bay; where the pilot stands goes to the server in pose datagrams (above), for the others there to
see.

### Setting up the sector

The Welcome's `field_seed` (u32) and `field_rocks` (u16) name the sector's debris field: clients
build it with `bc_sim::field::Field::generate(field_seed, field_rocks)`, identical to the
server's, and predict their suit against it. Its `landmarks` (u8) says how many of the compiled
landmarks the sector has: the first that many of `bc_sim::content::landmarks::LANDMARKS`, by
index (a client takes no more than it knows of). Their shapes and motion are compiled content,
so any change to them bumps the protocol version, as the field's generator does.
