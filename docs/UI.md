# The UI's look

What the page around the game (`web/ui.js`, `web/style.css`) and the cockpit HUD (`bc-client`'s `hud.rs`,
`instruments.rs`, `ui_panel.rs`) look like, why, and the rules a new screen keeps to. Read it before
adding a panel or a readout; check the result in the gallery (`scripts/build-web.sh page`, then
`/?gallery`) and, for the HUD, the showcase's `chase` scene, from
outside (camera 1) and from the seat (2) (`scripts/e2e.sh gfx webgl2 --grep chase`).

## What the nearest games teach

Looked at in October 2026 (store screenshots, reviews, players' complaints):

| Game | What works | What players hold against it |
|---|---|---|
| Armored Core VI (2023) | Near-monochrome off-white on dark; what a fight needs (the target's armour and stagger, your own) packed round the reticle, the rest at the edges. The garage: a selected row is a solid light bar with dark text, part names large, numbers right-aligned, better and worse in colour. | Every bar the same colour; magazines unlabelled; weapon status tiny in a corner; slow screens between the garage and the sortie; no HUD options. |
| MechWarrior 5: Clans (2024) | One teal for everything, red for damage; thin lines, small capitals; weapons as a table (name, ammo, range); the objective under a short teal bar; the Mech Lab's tabs as words across the top, part cards round the 3D mech. | A screen for every body part. |
| Daemon X Machina: Titanic Scion (2025) | White, thin: armour as a bar along the top, weapons as slanted cards with a large ammo number and a small name; the hangar's list beside the parameters it changes; one red accent. Adjustable HUD, colour-blind options. | Cumbersome menus at the start. |
| Mecha BREAK (2025) | Armour and boost as arcs either side of the reticle; the ammo count large beside it; a distance on each target. | Menus slow, cluttered and deep, like a phone game's; low contrast; icons hard to tell apart. |
| Titanfall 2 (2016) | Restraint: the screen is clean and only gets busy when the Titan's Core is ready; the reticle floats with the movement. | |
| Hawken (2012) | Precise and military, built into the cockpit, yellow as its one accent. | |
| Gundam Breaker 4 (2024) | The counter-example: gradients, hexagons and frames everywhere. Fun for an arcade toy, tiring for an MMO you live in. | |
| Zone of the Enders: The 2nd Runner | Holographic wire panels in the cockpit: the anime's glow. | |

Sources: [Steam store pages](https://store.steampowered.com) of each; [The Gemsbok's critique of Armored Core VI](https://thegemsbok.com/art-reviews-and-articles/armored-core-vi-6-fromsoftware-critique-mechanics-analysis/);
[TechNode on Mecha BREAK's launch](https://technode.com/2025/07/04/mecha-break-launches-globally-but-faces-widespread-player-criticism/);
[Kotaku on Titanfall 2's crosshairs](https://kotaku.com/im-loving-titanfall-2s-crosshairs-1788237294); [HUDS+GUIS on Hawken](https://www.hudsandguis.com/2013/11/27/hawken-mech-huds/);
[RPG Site on Titanic Scion's settings](https://www.rpgsite.net/feature/17774-branching-path-daemon-x-machina-titanic-scion-pc-settings-breakdown).

## The rules

1. **One column, or the thing itself.** A menu is one big column of dark glass down the left (`.sheet`), and the
   game keeps the rest of the screen. What's about something standing in front of the pilot is on it: the
   suit's console is tags on the suit's own parts. Nothing is a panel floating in the middle of the view. Words
   over the world stand on a plate of the same glass (`palette::GLASS_ALPHA`), shared with the HUD.
2. **Colour is meaning, and little of it.** White is what is; amber is what to do (one amber thing on a screen:
   the button to press, the money); red is what's wrong; green what was gained; pink the Orrery. The rest is
   the label blue. Two gauges never differ by colour alone: each is labelled (Armored Core VI's fault).
3. **Chosen is inverted.** The choice, the row, the chip or the tag that's chosen is a light plate with dark text
   (Armored Core VI's garage, Titanic Scion's hangar); one that's only pointed at is tinted. The open tab is
   underlined.
4. **Large, and in words.** Nothing is smaller than 15 px in a 1600 × 900 window, and everything on the page
   scales with the window (`rem`), as the HUD does. A label is small beside the number it names. A button says
   what it does and for how much: SELL FOR 882 CR, not ORDER.
5. **What stops you is what's next.** Short of something the Exchange has, the amber button buys it, for as much
   as is missing, and leads back; a button that can't be pressed says why on itself.
6. **Quiet until it matters.** Out of a fight the HUD shows the flight and little else; a caution, a lock,
   a missile come up when they happen and go when they're over (Titanfall 2). The page shows nothing over the
   world it doesn't need to. Of the suits in view one is the **focus**, named in full with a bright bracket
   (your lock-on, else your missile lock, the Orrery's pick, the nearest hostile locking on to you, the nearest
   hostile); anyone within 600 m is named too, a few others and whoever is locking on to you carry their range
   (`LOCK 2.1 km`), the rest are dimmed brackets, and no tag lands on another (`bc_client_core::tags`).
7. **Fast.** Nothing animates for longer than a quarter of a second or stands between a key and what it does
   (Mecha BREAK's and Armored Core VI's slow menus); motion stops when the browser asks for less.
8. **Keys as caps.** What to press is drawn as a key (`E`), then what it does.
9. **Numbers, not tables.** What's shown in a suit is its readings (`bc_client_core::instruments::Readings`),
   apart from how they're drawn: the game reads them off the suit, the showcase makes them up. A weapon is a
   column (its key, a word, a large number or `RDY`, a bar), what holds it up in place of its name; the suit
   is its silhouette and its three worst parts; a gauge is a bar of lit segments, white, a store amber under
   half and red under a quarter, a load amber over 60% and red over 85%.

## The HUD in a suit

Reworked 2026-12-30, after the owner picked it from three directions drawn over the game: **an open canopy
from the seat, and a ring round the sight from outside**. Nothing is ever a panel floating over the world.

- **From the seat** (`bc_model::cockpit`, `instruments`): the world the whole width of the view, two slim struts,
  and one low dash. The radar's sphere is in its middle with the speed and the G either side; the suit
  runs along the left wing (silhouette, what's hurt, boost, heat, energy), the arms along the right, with the
  target after them in a fight and the hold out of one. The rail across the top says what to do, and under it
  the Orrery's word, or the law's near the reach's line. It's laid out in the view's own pixels
  (`cockpit::VIEW`), its screens square to the eye so they read straight, and stays put whatever the field of
  view; in a narrower window its ends draw in. The holo cockpit (K) is the same dash without the frame.
- **From outside** (`sight`): no dash, so in a fight a ring round the crosshair (the torso's armour on the left,
  the boost on the right, the heat under it), the speed and the G at its feet, the weapons in a row at the
  foot of the view and the silhouette in the corner. Out of a fight: how fast, the hold, and what to do.
- **Quiet until it matters** (rule 6): a fight is a trigger down, a lock either way, a hit, a hostile inside
  1.5 km, and six seconds after (`instruments::Fight`). The armour's arc shows then, or under half; the boost's
  whenever it's being spent. The status lines say only what's wrong (the autopilot, FA OFF, a slow link).
- **The focus** has a plate standing on its corners: its name, its torso's armour, its range, and what's going
  on with it. A suit's corners grow with it as it nears. Tags and plates are dark behind their words, so a
  beam or a sunlit hull doesn't wash them out, and the marks on the world keep clear of what's written.
- **A caution** comes up between the sight and the dash, and says which way (`LOCKED ON · BEHIND`).
- **A small window** (under 620 px high): the dash leaves out the names and numbers its bars and silhouette
  say already, and draws the rest larger.
- **The launch shot** has the view to itself; the HUD comes up as the pilot gets the controls.

## The menus

Reworked 2026-12-31, after the owner picked it from three directions drawn over the game: **one big column, and
for the suit its own parts** ("C, with B for the suit").

- **The column** (`.sheet`): 40% of the window for a few big choices (the title, the menu), 54% for something to
  read or pick from (the settings, the controls, the shops), always from the left edge, always full height. ↑↓
  go through the choices, Enter takes the one that's lit, Esc goes back.
- **The title**: the wordmark, LAUNCH, THE COLONY, CONTROLS, SETTINGS (BACK TO ELO PROS on the store's copy), and
  at its foot the pilot (the callsign to type over, the wallet) and the server with who's out there
  (`/status`). THE COLONY and CONTROLS are pages of the same column. Under arcade rules the suits to pick from
  are under LAUNCH. It's up from the page's first moment: the game downloads behind it, LAUNCH fills as it comes
  (boot.js's steps, `bc-boot`) and opens once the game has sent `init`; a boot that fails says so under it, with
  RELOAD, TRY WEBGL 2 and COPY DETAILS. Until the world draws, a still of space at L1 stands behind it. With
  `?autoplay` it's only the link's state.
- **The menu** (Esc): RESUME, SETTINGS, CONTROLS, REPORT A BUG, and the way out named for what it does (PARK &
  DISCONNECT); where the pilot is under its name, what leaving means at its foot.
- **Settings and controls**: large rows by section, a chip for each section that jumps to it. F1's sheet opens at
  the section for where the pilot is, and isn't modal: flying goes on beside it.
- **The shops** (STORES, FABRICATOR, EXCHANGE, CHARTER, KITCHEN): chips for the kinds, a list, and a **ticket**
  to the right for the row that's chosen: what it is, how much, and the one thing to do. ↑↓ a row, ←→ a kind,
  Enter does it. The Exchange's ticket says what the amount would fetch or cost right now, read off the book
  level by level (the colony re-prices as it buys: `exchange::LEVELS`), and takes it; under *Name your own
  price* are the book and an order that can wait on it. What the server said is at the column's foot.

Its states are the gallery's `title*`, `pause*`, `settings`, `help`, `fabricator`, `stores`, `exchange`,
`charter` and `menu` scenes.

## The suit's console

The bay's SUIT tab has no column. The camera leaves the pilot's eyes and stands off the suit in its gantry
(`bay::Refit`, eased in a quarter of a second; the drag and the wheel are `suit_view`), and each of its six
parts has a tag with a line to the part itself: the game says where each is on the screen as the suit is turned
(`onfoot::mark_parts`, `bcUi.marks`). A tag has the part's armour, what's wrong inside it and what hangs on it,
amber or red. It opens on the first that needs something.

The tag chosen opens into a card: the weapon on it, its damaged systems, its armour, a spare in the stores, the
suit without it. One is open at a time (↑↓), with the numbers it changes, each a bar with a mark where the suit
stands now and the change in green or red (the console's `refit`, worked out by the hangar's own fit and strip
on a copy, so it can't disagree with what the server will do), what it takes from the stores, and the one thing
to do (Enter). What isn't a part is at the right's foot: EQUIPMENT (its mounts, ←→), PAINT, FUEL AND SERVICE
(the propellant's grades, the workshop, wear, every number, taking it all apart). 1 to 9 open them all.

Under its feet is its plate: its name, whether it would launch and without what, and its mass, delta-v and
acceleration, with what's being looked at on it. After a hard sortie MEND IT ALL (M) is there too. The paint is
the livery's body, trim, accent, sensors and decal: swatches (a ◆ on those that come with a cosmetic on Elo
Pros), the draft drawn on the suit (`paint_preview`) until PAINT IT pays for it. Its states are the gallery's
`suit*` scenes.

## On foot

The objective is a line across the top, as the HUD's in a suit is, and under it for a while how to do it from
where the pilot is (`map`). Nothing of it shows under a terminal or the menu. The bay's line is top left, what E
does by the dot, the town's radar bottom left.

## Reports

F7 (or REPORT A BUG on the pause menu and the controls sheet) opens a one-line composer low over the
world: a row of kinds (LOOKS WRONG, THE WORLD, CONTROLS, LAG, NUMBERS, OTHER; Tab steps them), a
line for what happened, Enter to send, Esc to close. The page owns it (`web/ui.js`, "Reports"), so
it works while the game doesn't; the game is only told (`report`), and its keys and the pointer
stand aside. As it opens the game takes the frame with Bevy's `Screenshot` (`bc-client`'s
`report.rs`: the world, not the page over it), halved to at most 960 wide, and the page makes the
PNG; the composer says when it's taken, and sends without it after a few frames' time (two seconds
at least). A report carries the build (`window.BC_BUILD`, which `scripts/build-web.sh` and
`scripts/publish-web.sh` write), the doc to read first (by its kind and where the pilot is), an
allowlist of `window.__bc`'s fields (where they stand, the frame rate and the graphics, the link's
counts), the browser and its GPU, and the console's last errors: never the pilot's sign-in, wallet,
callsign or resume token (the picture is the world as drawn, so it can show what's drawn in it). A
send that fails keeps the words. A crash files itself once a page
(`boot.js`): a trap after a panic, a lost graphics context, or a boot that never started, as a
beacon. Both go to the game server's `POST /bugs` (`bc-server`'s `bugs.rs`, there with a data dir),
which writes `bc-report-<id>.json` and `.png` under `<data dir>/reports/` in the document the Elo
Pros intake takes (`scripts/publish-web.sh --reports <url>` points a published page at that intake
instead); `scripts/reports.py` ranks them by fingerprint, and `scripts/pt report` files one as an
agent.

## Next

- HUD options: its scale and opacity as settings (`settings::KNOBS`), as Titanic Scion has them.
- The suit's console: light the chosen part on the suit itself.
