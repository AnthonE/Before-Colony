# Peers: what the nearest games teach us

> **The old city is gone** (2026-12-29, `DECISIONS.md`): what this page says of the cylinder's city (its trams,
> homes, Markab, Blast Hall and course, desks and Exchange floor) is the record of what was built and learnt
> there, and the docs it names for it (`COLONY.md`, `TRAINING.md`, `SUITS_INSIDE.md`) are in git before then.
> What's being built now is `NOW.md`.

A survey (October 2026) of the games that each have a piece of Before Colony's fantasy: live in a
working colony city, walk to the hangar, and launch a suit into space. It says what each has
and lacks, what we take from it and where that lands in our code, and ends with a list, most
important first. `docs/CONTROLS.md` covers what players of these and other games expect of the
controls; this covers the rest.

Claims marked *unverified* come from secondary sources only. The sources are listed at the end.

## Is anything like it?

No. Nobody ships the whole fantasy. The nearest games each have one piece of it:

| Game | What it has | What it lacks | What we take |
|---|---|---|---|
| A licensed 6v6 anime-mech shooter (2018–) | Anime suits with manual aim, in space and on Earth; a map inside a derelict colony [P1] | A world: it's 6v6 matches | Cost brackets; close quarters as the way into free aim; new suits as the cadence |
| VRChat's Space Colony "Island-4" (2021) | An O'Neill cylinder 8 km across and 32 km long, curve gravity, crowds [P2] | Mechs, combat, anything to do | The scale is the draw; hanging out needs a way to talk |
| Star Citizen (alpha) | Walk a city, ride a lift to your hangar, fly to orbit [P3] | Mechs; a 1.0, after $1 billion | Stage the transitions; shared spaces are griefed without weapons; jobs from the city |
| A licensed fandom metaverse (2022–) | Promised: virtual space colonies for the fandom [P4] | Delivered: a shop and model-kit scanning | Every place needs a verb; people want their own build |
| A licensed customisation game (March 2027) | Customised suits, colour schemes, hordes and bosses [P5] | A world; colonies | PvE that escalates; a colour scheme is expected |
| X-Wing (1993) and TIE Fighter (1994) | A hub of doors to walk between, training before the war, a cockpit to read, music that follows the fight [P7][P8] | A world: the hub is a picture | Training as a place (`TRAINING.md`); briefings, a debrief, a film room |
| The mech games: Titanfall (2014, 2016), Armored Core VI (2023), MechWarrior and BattleTech, Steel Battalion (2002), Mecha BREAK (2025), Daemon X Machina (2019) | How losing a mech is handled, how a fight builds to its climax, how a build is tried and paid for [P13]–[P22] | A world: matches and missions | Doom and ejecting, stagger, power earned in the fight, a debrief, a test range, aces, salvage as pay, the enemy's gun |
| Mecha Royale (2026, indie.fun) | A browser mech battle royale: parts fitted in the field, crews in one mech, missile locks with counters [P24] | A world: it's matches | Guns that shoot missiles down; a HUD that says why; a death report; a boot that says when it's stuck; wrecks that die their own way |

Before Colony already has the chain in outline: the city, the cap lift up to the bay (`DESIGN.md`,
"The First Colony, inside"), the catapult into space and the dock home ("Sorties"). None of them
ships that. What we lack is what makes a chain worth walking: **reasons to cross it again and
again, and people to cross it with**. Most of what follows is one of those two.

## The licensed 6v6 shooter

The nearest licensed anime-mech game: manual aim with no lock-on button (`CONTROLS.md`, "Where we
break convention" 4), suits from every series of its franchise, and still adding them (two more in
the summer of 2026, *unverified*).

- **Cost brackets.** Every suit has a cost and a room sets the range it allows, so a low-cost fight
  has no flagships in it; a costlier suit waits longer to sortie again [P1]. We gate by price
  instead: a new Argo is about 41,000 credits of parts, a Lodestar 175,000–223,000 (`DESIGN.md`,
  "Survival"). A price keeps Lodestars rare, but doesn't keep a fight fair once one turns up. A suit's
  cost can be worked out from what it is (its stat sheet, `bc_sim::tuning`, or what its parts fetch
  on the Exchange) and used wherever we choose who fights whom: contract tiers, and the drones sent
  after a pilot.
- **Close quarters teach free aim.** Its derelict-colony map (2020) is a wrecked colony: collapsed
  buildings, the old roads on the ceiling. Its developers built it for closer, more ground-like
  fighting with less room to climb, and said why: it suits players still learning to hit with
  bazookas and beam rifles in space [P1]. That is our "unhittable" risk (`CONTROLS.md`, "No lead
  pip without the Orrery"). We have close quarters already, Fornax's Aft Well and Hermit's craters, where
  suits fight on their feet (`DESIGN.md`, "Surfaces"). The colony's inside stays weapons safe by
  law (`SUITS_INSIDE.md`) but for the Blast Hall's training rounds (`TRAINING.md`), so a hot
  interior would have to be somewhere else: the axis port's scaffolds, or the building site's
  frames.
- **Infantry beside the suits.** Pilots fight on foot among the suits, planting charges in
  bases (*unverified*). Ours walk only in the bay and the city; on foot in the sector is on the
  roadmap (`DESIGN.md`, "Surfaces, next").
- **New suits are the cadence.** A match game lives on its roster. Our frames are code, not art
  (`bc-model`, all procedural), so a frame costs its row in `bc-sim/src/content/frames.rs`, its
  model and its kit; two more frames are next on the roadmap.

What it can't teach us is a world: its suits live nowhere between matches.

## Island-4

A fan-made VRChat world: an O'Neill cylinder at O'Neill's own size, 8 km across and 32 km long,
with gravity that curves with the floor, so you can run all the way round and come back to where
you started. It was one of VRChat's most popular worlds, on its home screen [P2]. There are no
mechs and nothing to do.

- **The scale is the attraction.** People came to stand in it. Ours is 6.4 km across and 32 km
  long, with three cities in it (`STORY.md`, "The First Colony"), and the cap lift's ride down the
  end cap with the whole colony in view is the moment players will remember (`Seq::LiftDown`,
  `bc-client/src/onfoot.rs`). Keep it skippable, but give every new pilot their first ride (P0 3).
- **Hanging out needs a way to talk.** A VRChat world is a room full of voices. Ours was silent,
  with no chat, emote, wave or seat anywhere. Since P0 there's the colony's radio (in the city,
  what's said shows over the speaker's head) and seats out in front of The Arrival, our bar;
  since 0.3, proximity voice (push-to-talk on `: through the air to whoever's within 30 m on
  foot, over a suit's radio to the suits in its sensor range; `/mute` on the client);
  still no emote or wave, and inside, its counter has the Almagest's Most Wanted pinned up behind the
  bar and its menu, the colony's staff's meals (`LIFE.md`, L1). Pilots pass each other in flight suits of their own colours;
  together they can talk and sit, and nothing more.
- **Physics as a toy.** Its players run the circle because they can. Our gravity falls with height
  (`bc_sim::colony::frame::gravity`: 1 g on the ground, less up a tower), and nobody is given a
  reason to feel it. A place near the axis, where a jump carries a long way, would be one.

## Star Citizen

The game that does the fantasy's other half: walk through a city, ride a lift to your hangar, fly
out to orbit. It passed $1 billion crowdfunded in May 2026, after 14 years and with no 1.0 [P3]. It
flies ships, not suits.

- **Don't buy seamlessness; stage it.** One seamless world is what has cost it most. We hide each
  change of place in a sequence the fiction already has: the cap lift's ride, the bay venting, the
  catapult down the tunnel, the glide in from the dock (`DESIGN.md`, "Sorties"). The city is a
  closed form of where you stand (`bc_sim::colony::city`): nothing of it is stored or streamed, so
  nothing of it can fail to arrive. Keep doing this.
- **Time to fun.** Its players have waited minutes for a ship to be "delivered", and its instanced
  hangars and elevators have lost ships and dropped people through floors [P3]. Our boarding,
  venting and catapult take about 10 s, and Space skips them (`onfoot.rs`). But a survival pilot
  then flies about 15 km from the launch gate to the drones, the fifth of their objectives in
  space. Measure the time from the title screen to the first thing that happens, and keep it
  short.
- **Weapons-free zones are griefed without weapons.** Its armistice zones have been abused by
  holding cargo elevators, ramming landing pads and, until it was patched, "healing" players into a
  stupor and stripping them [P3]. Our shared spaces refused that: other pilots are ghosts to
  you, vehicles collide with neither each other nor people, and a vehicle is its driver's alone
  (`COLONY.md`, phase 5). The owner has since chosen the other way for the city (`OPEN_CITY.md`):
  cars that collide and can be stolen, crime anywhere, and the Watch's suits and drones to answer
  it. The lesson stands as a list of what we still promise: nobody shut in their own home, nobody
  raided asleep outside the raid hours, and nobody's bay or suit lost to the street.
- **Jobs from the city.** Its missions are taken in a city and flown in space, which is what brings
  players back to the city. Ours come from the Charter Board (P1 6), begun: its patrols are
  taken at its desk in the city and flown in space, and what it pays for them waits at that desk
  (with the colony closed, a bay terminal's tab does both).

## The licensed fandom metaverse

Announced in 2022 by the publisher of the licensed games above: the franchise's fandom in virtual
space colonies, one each for games, anime, music and model kits, joined by a hub. It opened in 2023
as a test colony: a shop for real model kits, and your own kit scanned with a phone to see in 3D
[P4].

- **Every place needs a verb.** A colony that's a shop isn't a place to be. Each of ours now has
  one thing only it does, and its door's prompt names it (`COLONY.md`, 2.6): Hub Gate the lift
  home; the Exchange floor an order at your own price that waits on the book; the Charter Board's
  desk posting contracts, taking patrols, the charter, and paying out what the Board holds for a
  pilot (a flight certificate's beam rifle among it); The Arrival meals, the Most Wanted and a
  pilot's terms for an ace; the Proving Ground its board and the test range. The bay's terminals do the
  routine work and point at the desks for the rest, and the objectives walk a new Arrival to each
  in turn. Still a shop front: the building site is `Stage(0)` everywhere it's asked
  (`bc_sim::colony::city::Stage`), so nothing a pilot does can build it out.
- **People want their own build.** A model kit is one *you* built and painted, and scanning it in
  was the metaverse's pitch. Every Colonies Argo in our sector is the same blue, white and red
  (`livery`, `bc-client/src/suits_vis.rs`), and nothing a pilot owns says it's theirs but the
  callsign over it.

## The licensed customisation game

The same publisher's next licensed game, out March 5, 2027: a suit customised with weapons, frames,
thrusters and a colour scheme of your own, against hordes of enemy units and towering bosses [P5].

- **PvE that escalates.** Ours is a patrol: 24 drones in squads of four, a squad topped up
  every 4 s however many pilots are out (`target_drones`, `bc_sim::config`). There are no
  offensives, no convoys and nothing big. A fight that builds is what brings in the player who
  doesn't want to fight people.
- **A colour scheme is expected.** It paints the suit your way; so will every anime-mech game
  players hold us up against.

## X-Wing and TIE Fighter

LucasArts' space combat sims, made by Totally Games (Lawrence Holland and Edward Kilham) for
MS-DOS in 1993 and 1994. The owner brought them in for their feel. They have no world and no city.
What they have is what a new pilot needs: somewhere to learn before it counts, and a cockpit that
tells you what's going on.

- **The hub is a place with doors.**
  - X-Wing's concourse is the spaceport of the Mon Calamari cruiser *Independence* [P7]:
    - the left hangar door leads to the Proving Ground, the middle one to Historical Combat;
    - the desk on the right is the Tour of Duty;
    - small doors lead to the Tech Room and the Film Room, and Registration is bottom right;
    - pointing at anything names it.
  - TIE Fighter's is a two-level atrium, with stormtroopers at its doors [P8].
  - Ours is real: Hub Gate's square, and its places behind their doors (`COLONY.md`). Their doors
    map onto ours:

    | X-Wing's door | Ours |
    |---|---|
    | Proving Ground | the Blast Hall (`TRAINING.md`) |
    | Tour of Duty | the Charter Board's desk: its contracts, patrols and pay |
    | Tech Room | the maintenance console's stat sheet |
    | Registration | signing in with a wallet |
    | Film Room | nothing yet (below) |
- **Training before it counts, against a clock.**
  - **X-Wing's Pilot Proving Ground ("the Maze")** [P7][P9]:
    - gates on platforms floating in space, flown in order;
    - targets on the platforms, and on later levels turrets that fire back;
    - all of it holographic and "safe" to hit, but a hit stops you and costs time;
    - eight levels per craft, each with less time, then a flight badge.
  - **TIE Fighter's Training Simulator** [P8][P10]:
    - a twisting tunnel of fans and turning disks, each with a window to slip through;
    - each target hit adds two seconds;
    - "after Level 8, the course stays the same, but you have five seconds less".
  - **TIE Fighter's Combat Chamber:** four missions per craft, with lessons radioed in mid-flight,
    and a bronze, silver or gold medallion for them.
  - **What we take:** the Proving Ground (`TRAINING.md`), built: a ring course in the colony's air,
    timed, with a par and a certificate; the Blast Hall's drill, its targets lit one at a time
    against a clock that each one struck puts time back on (the Maze's added time); trainers
    boarded in the hall; and the day's best on its wall, X-Wing's high-score table. A first
    certificate earns the Charter Board's beam rifle, X-Wing's badge as something to fly with.
- **It teaches the machine.**
  - The official guide's tips for the Maze are about energy [P9]:
    - to slow down, raise laser recharge rather than cut the throttle;
    - shunt laser energy into the shields;
    - balance the shields front and rear.
  - Our suits are machines too (reactor, heat, systems, propellant: `DESIGN.md`, "Suit systems and
    malfunctions").
  - The first course teaches what the colony does to a suit. A later one could teach heat and the
    tank.
- **A cockpit you read** [P7][P8].
  - The Combat Multiview Display: the target's name, shields, hull, systems, distance and cargo.
    In TIE Fighter it shows the target as a 3D model, turned as the target is turned to you.
  - A target box that's yellow out of range, red in range, and green with a firing solution.
  - TIE Fighter's threat lights: the missile light blinks yellow while a lock is being made, and
    turns solid red once it's made.
  - Front and rear sensor scopes, whose dots dim with range.
  - Ours has the lock-on's bracket, the lead `◆` and the lock tones (`LOCK.md`,
    `bc_sound::cockpit`). The missile warning that goes from blinking to solid is the piece to
    check ours against.
- **Music that follows the fight.** iMUSE switched cues on events without a seam [P8]: a friendly
  or hostile arrival, a capital ship dropping out of hyperspace, a goal done, a victory, a failure.
  (The 1998 re-releases replaced it with looped CD audio, which fans count a loss, *unverified*.)
  Ours crossfades between calm and combat (`bc_sound::music`). iMUSE's lesson: give the music cues
  for events, not just a level of danger.
- **Briefings, and a secret order** [P8][P11].
  - The briefing is an animated map that scrolls and zooms to each group of ships.
  - In TIE Fighter you can also put questions to the deck officer, and a cloaked figure gives
    secret objectives: the Emperor's Secret Order. It has six circles, reached by flying its goals,
    and a tattoo that grows with rank.
  - Our take:
    - the Charter Board's contracts (P1 6) should brief on the chart, which already flies its view
      to things and draws courses (`chart.rs`);
    - `STORY.md`'s shady contracts could carry a second order from someone else.
- **A debrief, ranks and medals** [P7][P8].
  - After every mission: accuracy, goals, kills and losses.
  - Ranks by score; medals presented by Mon Mothma; patches on the pilot's sash.
  - Ours says what came home (`DESIGN.md`, "Sorties"). A debrief, and a pilot record that shows
    what a pilot has done, are the take.
- **The Film Room** [P8].
  - A mission is recorded and replayed from any ship's camera.
  - "Enter Sim" lets you fly on from any moment.
  - Our simulation is deterministic to the bit (`ARCHITECTURE.md`, "Determinism"), so a sortie's
    inputs replay it exactly. A film room is cheap for us once the server keeps the inputs.
- **Simple to fly, and your own path.**
  - Holland: "I like to keep the controls as simple as possible, so someone can jump in and enjoy
    the game… I want them to be able to hop into the cockpit and fly" [P12].
  - And: "We wanted it to be a flexible game system that allowed people to do different parts, not
    be forced to go always along the path" [P9]. Our objectives come in any order (`DESIGN.md`,
    "Objectives and the chart"), and the Proving Ground is recommended, never required.
- **A small cog in a war.**
  - TIE Fighter's guide: "a starfighter is only a small part of the Imperial plan" [P10].
  - Holland: "the heroic scale of a single guy having an impact… but still you wanted the sense of
    the larger story going on around the hero" [P9].
  - The Charter Board's quiet war of bounties is ours (`STORY.md`).

## The mech games

The owner asked what Titanfall and games like it teach. They are match or mission games, with no
world between fights. What they have is how a mech fight feels: how a mech is lost, how a fight
builds to its climax, how a build is tried and paid for. `CONTROLS.md` already took their
controls (Armored Core VI's Quick Boost became our burst step, Zone of the Enders our lunges,
Titanfall 2's executions the cut to third person). This is the rest. `ROADMAP.md`, "The mech
games", says how each is built.

### Titanfall (2014) and Titanfall 2 (2016)

- **A mech is doomed before it's lost.** A Titan at zero health is *doomed*, not destroyed
  [P13].
  - In Titanfall 1 its doomed health drains away over a few seconds: 4.5 s at most, three times
    as long with the Survivor kit.
  - In Titanfall 2 it doesn't drain by itself, and a doomed Titan can fight on all match.
  - Either way the pilot can eject, thrown high into the air (killing one up there is "goosing").
  - Kits eject the pilot the moment the Titan is doomed (Auto-Eject; Titanfall 2's Stealth
    Auto-Eject also cloaks them). Nuclear Ejection detonates the Titan's core after the pilot is
    out: three seconds, then massive damage to everything near, its own pilot included if they
    don't get clear.
  - **Ours** (`DESIGN.md`, "Doom and ejecting"): a pilot's breached suit is doomed for 3 s, and
    blows landing on it cut the time short (Titanfall 1's way). U ejects, and the colony's tugs
    bring the wreck home. Held, U blows the reactor with the pilot aboard, the anime's way (below).
- **AI troops make a match a battlefield.** Attrition fills both sides with AI grunts, spectres,
  stalkers and reapers. They score points: a grunt 1, a reaper 3, a pilot 5 [P13]. Respawn's
  community manager: the AI "gave players who are newer something to shoot at and gave them a
  way to help their team", and "really helps make the battlefield feel alive" [P14].
  - **Ours:** the drones already are that. Wherever PvP comes to live (P1 10), keep the
    drones in the fight and pay for both.
- **Power is earned in the fight.**
  - Titanfall 1 built a Titan on a countdown that kills shortened: 4 minutes from the start of a
    match, 2 after losing one [P15].
  - Titanfall 2's technical test took the passive gain out. After players objected, Respawn put
    "a small passive amount of Titan meter every few seconds" back [P15].
  - Its Core ability builds on its own, faster from damage dealt and kills, and a battery adds a
    fifth [P13].
  - **Ours:** Full Salvo charges the same way, slowly by itself and faster from the fight.
    It charges from blows taken too: that part is ours, not Titanfall's.
- **Being on foot is a choice, not just being prey.** A pilot can rodeo an enemy Titan. In
  Titanfall 1 they tear off its plating and shoot into the hull; in Titanfall 2 they pull out its
  battery, which a friendly Titan takes for its shield and Core. Pilots carry anti-Titan weapons
  as well [P13].
  - **Ours:** pilots aren't on foot in the sector yet (`DESIGN.md`, "Surfaces, next"). When they
    are, they need something to do against a suit, or nobody will step out.
- **A mech you can read at a glance.** Titanfall 2 replaced Titanfall 1's three chassis, which
  took any loadout, with six Titans of fixed kits [P13][P16].
  - Producer Drew McCoy: "people had a hard time reading an enemy Titan and what its weaknesses
    were". The answer was distinct silhouettes, so players can "tell at a glance everything that
    [they] need to know" [P16].
  - Respawn's Carlos Pineda: Titanfall 1's Titan fights were "too repetitive", two Titans firing
    until one went down [P16].
  - **Ours:** the Lodestars already read at a glance. A survival Argo carries what its pilot fits,
    and its weapons must show on the model.
- **A great game can still die.**
  - Titanfall 2 reviewed 86–89 on Metacritic but sold below EA's forecast of 9–10 million. It
    launched between Battlefield 1 and Call of Duty: Infinite Warfare, "a rough window to launch
    our game" (Vince Zampella) [P17].
  - From early 2021 both games' servers were hit by DDoS attacks that made their online play
    unplayable. Respawn: "DDoSing in particular is just a hard problem to solve. Really hard."
    Titanfall 1 came off sale in December 2021 [P17].
  - **Ours:** an MMO's server is the game. What it does to stay up under abuse is `ROADMAP.md`'s
    review.

### Armored Core VI: Fires of Rubicon (2023)

- **Stagger.** "If an AC takes too many hits over a short period of time, its Attitude Control
  System will be overloaded, making it vulnerable for a short time", and a hit then is "a direct
  hit, dealing heavy damage" [P18]. Weapons differ in impact, and frames in how much they stand
  (attitude stability) and how fast they recover. How long a stagger lasts and how much more a
  direct hit does aren't published.
  - **Ours:** impact builds on a suit's attitude control until it's staggered (`DESIGN.md`,
    "Stagger"). It's the answer to our "unhittable" risk: a staggered suit tumbles and can't
    dodge.
- **Every mission's pay is net.** Ammunition and repairs are taken out of each mission's pay
  [P18].
  - **Ours:** a debrief on the way home: what the sortie earned, and what it cost.
- **Try before you buy.** The garage's test mode flies the assembled AC against a target,
  standing still or shooting back. Parts sell back for what they cost, so a player can "buy just
  to try" [P18].
  - **Ours:** the Blast Hall's trainers fly any build a pilot could make, with nothing bought.
- **The Arena.** Simulated one-on-ones against 29 named AI pilots, ranked from F to S. Each first
  win pays chips, credits, an emblem and the opponent's own build [P18].
  - **Ours:** the Almagest's aces, the Consortium's named drone pilots, on the Charter Board's Most
    Wanted, pinned up at The Arrival (`DESIGN.md`, "Aces: the Most Wanted").

### MechWarrior and BattleTech

- **A contract is negotiated.** MechWarrior 5: Mercenaries (2019) lets a mercenary trade pay
  against a share of the salvage and damage insurance. The points to spend come from reputation
  and standing with the employer [P19]. In BattleTech (2018): "Demand less salvage and less pay,
  and you'll earn more reputation" [P19].
  - **Ours:** an ace's bounty is taken as pay or as salvage rights to its wreck, and the Board
    signs a wreck over only to pilots of standing with the colony.
- **A war map needs players to fill it.** MechWarrior Online's Faction Play made the Inner
  Sphere's planets something player units fought over (a beta in December 2014, open to all in
  December 2015).
  - In 2016 PGI merged its fronts into one conflict: "we expect Faction Play queue times to
    drastically improve". In 2019 it replaced the queues with a single one [P19].
  - **Ours:** if pilots ever take sides (P1 10, option 4), plan the front for few players, and
    let agents fill it.

### Steel Battalion (2002) and Line of Contact (2004)

- **Ejecting is the pilot's job.** The controller had 44 inputs, three pedals, and an eject
  button under a plastic flap. "If the player does not eject when prompted, the player's in-game
  character will die and the game will delete its own saved data." Every mission started with a
  start-up sequence of switches [P20].
  - **Ours:** ejecting is a choice with a price (the wreck), never a deleted save.
- **An online war in turns.** Line of Contact, on Xbox Live, ran its war in rounds of eight
  weekly turns, with up to four factions fighting over one island. A pilot's rank, and each
  vertical tank with its own serial number, were kept on the server [P20].

### Mecha BREAK (2025)

- **Extraction.** Its PvPvE mode (Mashmak in the beta, Operation STORM at launch) is played on a
  256 km² battlefield. Squads loot, fight AI and each other, and get out alive with what they
  carry [P21]. That's our survival sortie.
- **Monetisation sank it.**
  - Its open beta peaked at 317,522 players and was rated Mostly Negative, over monetisation
    and progression [P21].
  - At launch a $40 limited-time offer popped up straight after the tutorial [P21].
  - Its Steam players averaged 21,833 a month in July 2025, and 826 in September 2026 [P21].
  - **Ours:** paint, and everything else, costs credits earned in the game (P1 7).

### Daemon X Machina (2019), and Hawken

- **Take the enemy's gun.** "Defeated enemies may drop ammo and weapons, which the player can
  obtain and use on the fly." A pilot can also leave their mech and fight on foot [P22].
  - **Ours:** a limb grabbed from a wreck fires its weapon from the hand that holds it.
- **PvP alone wasn't enough.** Hawken, a free-to-play mech arena, shut its PC servers in January
  2018. Hawken Reborn (2023) came back as PvE in Early Access, and has had no update in nearly two
  years [P22]. It's the customisation game's lesson again: PvE that escalates.

### And the anime

Mecha anime have a scene they come back to: a pilot, trapped, blows up his own suit with himself
aboard rather than let the enemy have it, and lives. That's our self-destruct: the pilot stays
aboard, and nothing is left for the enemy.

### Mecha Royale (2026)

A browser battle royale on indie.fun (October 2026), built on three.js with WebGPU or WebGL 2. The
mechs are ground walkers that drop together into a closing storm, start bare-fisted and fit the
weapons and limbs they find. It was built on a pirate-ship game (its text still has the helm, rum
and treasure maps). We read its public build: the page's notes, the game's bundle and its English
text [P24].

- **Missile locks with counters.** Three launchers trade lock time against reach: a cluster rack
  (280 m, 1.2 s, held within 11°), a rocket pod, and an LRM pod (the longest reach, 2.8 s, 7°).
  Every lock has a counter in a part: a flare rack (five decoys, each drags one locked missile
  off), a jammer head (nothing can lock on, and that's all it does), an interceptor laser (it
  shoots missiles down on the battery's power), and its assault rifle, whose rounds shoot
  missiles down.
  - **Ours:** the lock, chaff, the jammer and fire control were built already (`LOCK.md`;
    `content::kits`; the Eclipse; `ModuleKind::FireControlComputer`). What was missing was
    the counter in the pilot's own hands: now the rounds of the head guns, gatlings and machine
    guns shoot missiles down (`sim::missile`, "Point defence"). Only one launcher builds locks,
    so the launchers' trade-off waits for a second one.
- **The HUD says why.** Its notes quote players: "i was just standing still but my HP was going
  down". It answers with one alarm line that names the cause and the cure for as long as a drain
  lasts, and with an ammunition readout that says why a dead trigger is dead.
  - **Ours:** a weapon that won't fire said `---`, which could mean hot, empty, jammed or
    staggered. Now it says which, and what to do (`bc_client_core::holdup`); a leaking tank or
    a suit run hot gets the alarm line, with the rack's kit for it.
- **A death report.** "Killed by X · weapon", and a kill feed with the weapon in it.
  - **Ours:** the death screen said `SUIT LOST`. Now `Event::Kill` carries the breaching blow's
    weapon (protocol v28), the screen says who and with what, and so does the feed.
- **A boot that says when it's stuck.** Two of its loads failed silently on a "loading 0%"
  forever: a script that threw before any of its code ran, and an import that 404'd. Its answer
  is a plain script ahead of everything that names each real step, hears any script that fails
  to load, and calls a step stuck only once it has stopped moving, never a slow download.
  - **Ours:** the same, in `web/index.html`'s watchdog and `web/loader.js`: the steps (choosing
    WebGPU or WebGL 2, fetching the client with a meter, starting it, its first frame), a panic's
    message on the screen, and ways on (reload, try WebGL 2, copy the details). A WebGPU adapter
    request that never answers falls back to WebGL 2 after 4 s.
- **Wrecks that die their own way.** A mech's id seeds its whole death (limbs flying with their
  spin, plates shed, which way it topples, cook-offs, smouldering points), so every client sees
  the same death with nothing sent.
  - **Ours:** a wreck went up in the same three blasts at the same times. Now its slot and life
    seed the plan (`bc_client_core::wreck`): three to five blasts through what's left of it, now
    and then the reactor going last with a ring of armour, and a burn of its own length. Limbs
    stay the server's (a part shot off is its salvage chunk).
- **Crews.** A mech holds a crew: the captain takes the helm, crewmates take the shoulder pods,
  and the captain chooses "designate & lock" (the crew fire on one target) or free fire.
  - **Ours, later:** a Lodestar has one pilot, as in the story the Arrivals remember. A carrier or a transport with gunner
    seats could take the idea (`ROADMAP.md`, "Mecha Royale").
- **What we leave.** Its storm ring, lobbies and drop points fit a match, not a sector that
  stays. Its supply crates and rarity tiers would undercut an economy where a part's worth is its
  condition and its salvage. Its token and its pay for posting on X are monetisation of the kind
  that sank Mecha BREAK's reviews; ours is credits earned in the game (P1 7).

## Cars that drive on walls

Not a peer of the whole game but of one thing in it, the Markab (`DESIGN.md`, "The Markab"): the
colony's rocket car, which the owner asked for the day after a car maker's stunt (October 2026).

- **The rocket car's demonstration (15 October 2026).** At a rocket test site in Texas a driverless
  prototype drove up a curved ramp onto a sideways half-pipe and on round it upside down, held
  there by a fan under its floor (up to 2 g of suction, by its maker's vice-president of vehicle
  engineering); it backed down, ran back up, and left the ramp into a mid-air barrel roll, its
  cold-gas thrusters (developed with a rocket maker) righting it to land on its wheels, and it leapt
  clear over a row of its maker's vehicles. Ten thrusters in its top trim, by one report: at least
  four under it, two in the nose that righted it, and the rest in its tail for 0 to 60 mph in under
  a second; production is said to be 2028 [P25].
  - **Ours:** all of it is the Markab's: the fan's 2 g, ten jets in those three places, a leap,
    the nose jets turning it in the air, the tail's to 100 km/h in a second. Its first run is
    `?showcase=markab`, in the Blast Hall: up the back wall, hanging from the ceiling, back down,
    and out of the blast doors in a barrel roll.
- **The McMurtry Spéirling (2025).** A fan car that drove upside down: driven onto a rig that turned
  it over, it drove a short way inverted on its fans' downforce, which it makes at any speed
  (some 2,000 kg, more than it weighs), after the Chaparral 2J's fan of the 1970s [P26].
  - **Ours:** the load is the fan's at any speed, not the air's by the square of it, so a Markab
    can stop on a ceiling and hang there.
- **Rocket League.** Its cars drive the arena's curved walls and ceiling, boost, jump and fly, and
  turn and roll in the air [D1 in `CONTROLS.md`].
  - **Ours:** its keys where ours agree (`CONTROLS.md`, "The Markab"), its car camera turning
    with the wall. Its walls are curved; the city's are square, so the car rolls itself round
    every corner as round a quarter-pipe 3 m across (`markab::FILLET`), and over an edge only as
    slowly as the fan could hold it round, which is what makes a roof's edge a ramp.
- **What we leave.** The ball and the match. And collisions: like every car in the city it meets
  no other car and no person (`COLONY.md`, phase 5).

## The lesson under all of them

Nobody has built the whole thing because it is a city sim, a flight sim and a mech combat game at
once, each at full scale. Our answer so far:

- **One simulation and closed forms.** The city, the day, the trams and the bodies' poses are
  functions of the tick and of where you ask (`CLAUDE.md`, hot-path rules): nothing to store,
  stream or keep in step.
- **Procedural art.** No asset pipeline to feed (`DESIGN.md`: "All art is procedural").
- **Agents as population.** A world that's empty when its players are few is every MMO's risk.
  Ours has pilots who are agents (`STORY.md`, "The Arrivals"), though only the scripts start any
  so far.
- **Thin slices, joined end to end.** Every part is thin, and every part reaches the next.

The rule to keep: **connect before deepening.** A new system should send pilots along the chain
(city, bay, space, home) rather than deepen one link of it.

## What we take, most important first

How each is built (where it lands, the wire, the tests) is `ROADMAP.md`.

**P0: small, and worth doing before more players arrive.** All four are built (`ROADMAP.md`, "P0").

1. **A floor under loss.** A signed-in pilot whose only suit was destroyed, with nothing to build
   with and nothing to sell, had no way back into a cockpit. The starter kit goes only to a pilot
   with no record (`Hangar::starter`, `bc-econ/src/hangar.rs`; `enter`,
   `bc-server/src/net/session.rs`), and there was no insurance, loan or reissue. (A guest gets a
   fresh one every visit.) EVE insures every ship at 40% for nothing, as new players' safety net
   [P6]. Ours, built: the Charter Board reissues a worn Argo to a pilot with an empty bay who can't
   build one, at most once every half hour (`Hangar::reissue`). `STORY.md`'s "debt of 2,000
   credits" wasn't in the code; it's "an advance" now.
2. **Text chat.** The first thing anyone does in a shared place is say something. The plan was
   everyone near in the city (the plaza's interest, `bc-server/src/plaza.rs`) and the sector in
   space. What's built is one channel, the colony's radio, to everyone connected
   (`bc-server/src/radio.rs`, `bc-client/src/chat.rs`), on the control stream, off the hot path.
   T and Enter are throw and dock (`CONTROLS.md`, "Where we break convention" 3), so it opens on
   `/`, and on Enter wherever Enter docks nothing: on foot, and in a suit away from where it docks
   (`bc_client_core::dock`).
3. **Objectives along the chain.** Every objective was in space
   (`bc-client-core/src/objectives.rs`). Now they lead somewhere: a new Arrival rides the cap lift
   down, reports to the Proving Ground and earns a flight certificate, walks the avenue to the
   Exchange floor and the Charter Board's desk, earns standing, goes home to arm the suit with the
   Board's rifle, and only then flies out; later, the Most Wanted at The Arrival, an ace, a new
   Lodestar on the test range and siderium. Flying, the HUD keeps to what's done in space; on foot,
   to the chain's order (and back to the Charter Board's desk while it holds something for the
   pilot), and each how-line starts with the way there. On foot the next door is
   marked in the view, in the town, the bay and on Bay Row.
4. **The Arrival does something.** Seats out front (`COLONY.md`, 2.6), sat on and seen sat on,
   and it's where chat is easiest to find: what's said on the radio shows over the heads of those
   near you. Built; and at its counter, the Almagest's Most Wanted pinned up behind the bar, where a
   pilot's terms for an ace are settled, and its menu: the colony's staff's meals, felt in flight
   (`LIFE.md`, L1 and L2).

**P1: what makes the chain worth walking.**

5. **The Proving Ground** (X-Wing and TIE Fighter; the owner's ask). A place to learn a suit before
   it counts: a hall off Hub Gate's square, walked on foot, a trainer boarded there, and a course
   of rings through the colony's air against a clock (`TRAINING.md`). Built: the course, the hall,
   its trainers, its drill and its board; next, the hall's own course and a level ladder.
6. **Contracts on the Charter Board.** Jobs posted in the city, flown in space, paid at the desk:
   haul this, clear that claim, escort a hauler home (`DESIGN.md`, roadmap, "Contracts"), with the
   reward held in escrow as the Exchange holds its orders' (`bc-econ`). Star Citizen's mission
   givers, as our Charter Board. Begun (`bc_econ::charter`): supply contracts, the militia's
   patrols and the great works; posted, taken and signed at its desk, where its own pay (patrols'
   rewards, aces' bounties, a certificate's rifle) waits to be collected, and its patrol and ace
   pay are lines on the sortie's debrief.
7. **Liveries.** Body, trim and accent colours chosen at the suit's maintenance console, carried on
   the suit (`bc_econ::suit::Suit`) and drawn for everyone. Paint costs credits: a sink that sells
   itself. Built (`ROADMAP.md`, "Liveries"): the console's PAINT slot, a decal on the right shoulder,
   and premium swatches and decals that come with cosmetics a wallet holds on Elo Pros.
8. **Drone offensives.** Squads that scale with the pilots out, an offensive now and then against
   the dock or Fornax, and something big: a carrier that launches drones. The bounties already pay
   for it (`content::salvage::bounty`).
9. **Agents as population.** Flaneurs that ride the trams and go into the places (today's walks 60
   m back and forth, `bc-bot/examples/flaneur.rs`), and the server's own tugs, haulers and miners
   in the lanes (`DESIGN.md`, roadmap, "Traffic").
10. **Decide where PvP lives.** *Decided for the city (October 2026): crime anywhere inside, answered
   by the Watch, homes raidable in the raid hours (`OPEN_CITY.md`). Decided for space (2026-11-23):
   suits fight pilots away from the colony, and it's built (protocol 49, `ROADMAP.md`, "Where PvP
   lives"): past the colony's reach (5 km from the ring's hull and the hub, `bc_sim::colony::reach`)
   pilots of any side harm each other, inside it none, and survival's server runs it by default
   (`--pvp`).* Every human pilot still flies for the Colonies, whatever their client asks (the server
   decides: `bc-server`'s `net::game::side`, and the Welcome says so); what changed is that out in
   open space a pilot of your own side is fair game, and `DESIGN.md`'s hunted sleepers can be hunted
   by anyone out there. No engaged timer yet: a pilot who dives into the reach is safe at once.
   Star Citizen has armistice zones and lawless space; EVE grades its space by security.
   `STORY.md`'s "law and heat" is ours, and it needs a map of where the law holds.

**P2: depth, once the above is in.**

11. **Cost brackets** (the licensed 6v6 shooter), for contract tiers and the drones sent after a pilot.
12. **Close quarters outside the law:** the axis port's scaffolds, the building site's frames.
    Where free aim is learnt.
13. **Suits inside the colony,** once the building site gives them work (`SUITS_INSIDE.md`, "Why
    bring a suit inside?"): `Stage` moved on by deliveries.
14. **Low g near the axis,** as a place to play.

**From the mech games** (October 2026; how each is built is `ROADMAP.md`, "The mech games").

15. **Doom and ejecting** (Titanfall, Steel Battalion, the anime's self-destruct): a doomed suit fights on for 3 s;
    U ejects, and the tugs bring the wreck home; held, U blows it up. *Built.*
16. **Stagger** (Armored Core VI): impact overloads a suit's attitude control, and a staggered
    suit tumbles for a second, its thrust and weapons down, and takes direct hits. *Built.*
17. **Specials charged by the fight** (Titanfall's Core): Full Salvo charges slowly by
    itself and faster from damage dealt and taken. *Built*, for the Pincer Strike too.
18. **A debrief** (Armored Core VI's payout; X-Wing's debrief): what a sortie earned and cost,
    on the way home. *Built.*
19. **The enemy's gun** (Daemon X Machina): a weapon on a limb in hand fires from that hand.
    *Built.*
20. **A test range** (Armored Core VI): the Blast Hall's trainers fly any buildable suit, picked
    at its desk. *Built.*
21. **Aces, pay or salvage** (Armored Core VI's Arena, MechWarrior 5's contracts): named drone
    aces with bounties, taken as pay or as rights to the wreck. *Built*: the Almagest's nine, one out
    at a time, on the Charter Board's Most Wanted (at The Arrival) with a ladder; salvage
    terms need standing, and a bounty waits at the Board's desk.
22. **Staying up** (Titanfall's DDoS years): a review of the server's limits under abuse, and
    what it lacked: a Retry under load, a share per address, a ceiling, handshake deadlines and a
    limit on hangar requests (`ARCHITECTURE.md`, "Under abuse"). *Built.*

**From Mecha Royale** (October 2026; how each is built is `ROADMAP.md`, "Mecha Royale").

23. **Guns that shoot missiles down:** the rounds of the head guns, gatlings and machine guns burst
    a hostile missile they meet. *Built.*
24. **The HUD says why:** a weapon that won't fire says why, and a silent drain gets an alarm with
    its cure. *Built.*
25. **A death report:** who brought the suit down and with what, on the death screen and in the
    feed. *Built* (protocol v28).
26. **A boot that says when it's stuck:** named steps, a meter, a watchdog, and ways on. *Built.*
27. **Wrecks that die their own way,** seeded by the suit. *Built.*
28. **Crews:** gunner seats on a carrier or a transport, under a captain's fire policy. Open.

## Sources

The starting point was a survey the project's owner brought in October 2026. Its claims were
checked against:

- **[P1] The licensed 6v6 shooter.** Its developer newsletter on the late-May 2020 map update
  (bo2.ggame.jp/en/info/?p=37296); Steam discussions on cost ranges and re-sortie times
  (steamcommunity.com/app/1367080/discussions). The infantry and the 2026 suits come from the
  survey's own source (Techprincess), *unverified*.
- **[P2] Island-4.** Ryan Schultz on VRChat worlds (ryanschultz.com/tag/vrchat-worlds); MoguraVR
  on its opening (moguravr.com/?p=154015).
- **[P3] Star Citizen.**
  - Funding: Massively Overpowered (December 2025, past $900 million); gagadget (past $1 billion,
    May 2026).
  - Griefing: RSI Spectrum, "Cargo problem: rampant abuse of armistice privilege"; starcitizen.tools
    on Alpha 3.13.1 (med guns disabled in armistice zones).
  - Hangars and delivery: RSI Spectrum, "Alpha 4.0.1 current issues & updates"; a player's 2024
    early impressions (talisman.org/~erlkonig/writings/on-games/star-citizen/early-impression-2024).
- **[P4] The licensed fandom metaverse.** Automaton (March 2022, the plan; March 2023, the test
  colony).
- **[P5] The licensed customisation game.** Gematsu and AniTrendz (September 2026, the date and gameplay);
  Sortir à Paris on customisation and colour schemes.
- **[P6] EVE Online.** EVE University's wiki, "Insurance".
- **[P7] X-Wing.** The Collector's CD-ROM pilot manual
  (archive.org/details/Star_Wars_X-WING_STARFIGHTER_PILOT_MANUAL); Wikipedia, "Star Wars: X-Wing
  (video game)"; Wookieepedia, "The Maze (pilot proving ground)".
- **[P8] TIE Fighter.** Its pilot manual (archive.org/details/tie.-fighter-manual); Wikipedia, "Star
  Wars: TIE Fighter"; Wookieepedia, "Training simulator", "Combat chamber" and "Secret Order of the
  Empire".
- **[P9]** *X-Wing: The Official Strategy Guide* (1993)
  (archive.org/details/star-wars-x-wing-the-official-strategy-guide-1993).
- **[P10]** The TIE Fighter strategy guide (Prima) (archive.org/details/tie_figher_prima_strategy_guide).
- **[P11]** PC Gamer, "The making of Star Wars: TIE Fighter"
  (pcgamer.com/the-making-of-star-wars-tie-fighter).
- **[P12]** The Digital Antiquarian, "The Second Coming of Star Wars"
  (filfre.net/2021/02/the-second-coming-of-star-wars).
- **[P13] Titanfall's mechanics.** titanfall.wiki.gg: "Doomed State", "Survivor", "Auto-Eject",
  "Stealth Auto-Eject", "Nuclear Ejection", "Goosing", "Attrition", "Core Ability", "Rodeo",
  "Battery"; Game Informer, "10 tips for success in Titanfall" (13 March 2014); Wikipedia,
  "Titanfall (video game)" and "Titanfall 2".
- **[P14]** Xbox Wire, "Intelligent Design: Inside Titanfall's Artificial Intelligence" (18
  February 2014).
- **[P15] Titan meter.** Wikipedia (as [P13]); GamersNexus, "Titanfall: everything we know so
  far" (23 January 2014); TheSixthAxis on the changes after Titanfall 2's technical test (25
  August 2016).
- **[P16] Titanfall 2's Titans.** Rolling Stone, 2016 (Drew McCoy), seen as a search result only;
  PC Gamer, 7 July 2016, as Wikipedia cites it; Inven Global, "Redesigning Titan combat" (Carlos
  Pineda at GDC 2017, labs.invenglobal.com/articles/1230).
- **[P17] Titanfall 2's sales and servers.** VideoGamer (3 August 2016, EA's forecast); MP1st (1
  November 2017, EA on sales); Gamereactor (8 August 2017, Vince Zampella); Wikipedia (the DDoS
  attacks); PC Gamer, "Respawn to Titanfall players: 'Help is coming'" (April 2021) and on the
  Apex Legends hack (July 2021), seen as search results only; Shacknews 127921 (Titanfall's
  sales ended, 1 December 2021).
- **[P18] Armored Core VI.** PlayStation Blog, 27 April 2023 (the ACS); armoredcore6.wiki.fextralife.com
  ("Stats", "Missions", "Arena"); Gigazine and PCGamesN on the garage (August 2023); GGRecon on
  the Arena.
- **[P19] MechWarrior and BattleTech.** Sarna, "MechWarrior 5: Mercenaries" and "MechWarrior
  Online"; IGN's BattleTech preview (15 November 2017) via GameBanshee; Engadget (12 December
  2014); CGM (December 2015); PGI's patch notes 1.4.90 (13 December 2016) and of 21 May 2019.
- **[P20] Steel Battalion.** Wikipedia, "Steel Battalion" and "Steel Battalion: Line of
  Contact"; Time Extension, "The making of Steel Battalion" (6 January 2024).
- **[P21] Mecha BREAK.** Game Developer's launch press release (1 July 2025); its Steam page;
  Wccftech's Mashmak preview (24 February 2025); PCGamesN (5 March 2025); Technode (4 July 2025);
  SteamCharts (app 2452280).
- **[P22] Daemon X Machina and Hawken.** Nintendo's store page and Wikipedia, "Daemon X Machina";
  Wikipedia, "Hawken (video game)"; Hawken Reborn's Steam page.
- **[P24] Mecha Royale.** Its page (indie.fun/play/mecha-royale), its build's page and its
  comments, its game bundle and its English text catalogue, as served to a browser (12 October
  2026). Numbers are from the bundle's weapon tables.
- **[P25] The rocket car's demonstration.** Ynetnews, Benzinga and Yahoo Finance (16 October 2026,
  the stunt and its numbers); Autoblog via Yahoo Autos, "The New Tesla Roadster Just Did A Mid-Air
  Barrel Roll" (the half-pipe, backing down, the thrusters by place and the trims).
- **[P26] The McMurtry Spéirling.** Top Gear, The Engineer and Motoring Research on its run upside
  down.
