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

1. **Glass, not boxes.** A panel is dark glass (the ink at `palette::GLASS_ALPHA`) with fine scanlines and
   four corner ticks (`palette::TICK_ALPHA`, `TICK_LEN`) where a box would have its border. The page and the
   HUD draw it alike (`--ticks` in `style.css`, `ui_panel.wgsl`), from the same numbers (a test holds them).
2. **Colour is meaning, and little of it.** Cyan is what is; amber is what to do (one amber thing on a screen:
   the button to press, the key, the money); red is what's wrong; green what was gained; pink the Orrery.
   Everything else is the label blue and white. Two gauges never differ by colour alone: each is labelled
   (Armored Core VI's fault).
3. **Chosen is inverted.** The choice the pointer is on, in a list of them (the menu, a filter), is a light
   plate with dark text (Armored Core VI's garage, Titanic Scion's hangar). The open tab is underlined.
4. **Small labels, large numbers.** A label is 10–11 px, spaced wide, in the label blue; the number it names
   is plain, larger and in the readout font.
5. **A heading starts with a short bar** (MechWarrior's objective) and runs out into a hairline.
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

## The front screen

The title is laid out like Gates' menu (itself after Rust's, the launcher players of both know): the
wordmark and who you fly as along the top, a column of choices down the left (PLAY, THE COLONY,
CONTROLS, SETTINGS; BACK TO ELO PROS on the store's copy), the pane picked beside it in glass, the
world to the right. It's up from the page's first moment: the game downloads behind it, LAUNCH
fills as it comes (boot.js's steps, `bc-boot`) and opens once the game has sent `init`; a boot that
fails says so under LAUNCH, with RELOAD, TRY WEBGL 2 and COPY DETAILS. The server is a row, as
Gates' list is: up or not, its rules, the pilots and agents on it (`/status`), and THE COLONY reads
the same document for the sector now. Until the world draws, a still of space at L1 stands behind it. With `?autoplay`
it's only the link's state. Its states are the gallery's `title*` scenes.

## The suit's console

The suit's maintenance console (the bay's SUIT tab) is laid out like a mech lab: Armored Core VI's
garage, MechWarrior 5's part cards round the mech, Titanic Scion's list beside the parameters it
changes. The suit stands in the middle, the real one in its gantry: while the tab is open the camera
leaves the pilot's eyes and stands off its front (`bay::Refit`, eased in a quarter of a second), the
page sends the drag and the wheel as `suit_view`, and the panel's middle is clear glass, each part
round it a pane of its own. Across the top, the suit, whether it would launch (and why not) and its
totals; under them the slots as numbered tabs (1–9 and 0: the six parts, the weapons, the
equipment, the service, the paint), a square where one needs work (red: missing or failed; amber: damaged, worn, a weapon not
fitted, the tank low). It opens on the first that does.

Down the left, the open slot's choices as cards: what's fitted, what the stores hold for it, the
slot empty. Each card is a few rows of the stat sheet, the ones it changes, as bars with a tick where
the suit stands now and the change in green or red (the console's `refit`, worked out by the hangar's
own fit and strip on a copy, so it can't disagree with what the server will do). Round the suit,
a callout per slot (the suit's right on the left, as it faces you). On the right, the chosen card in
full: what it is, its rows, how you fire it (a key against each mount and the special), the stat sheet
as it would launch with it, and the one thing to do, amber, at the pane's foot. ↑↓ choose, Enter
does it. The paint's cards are the livery's body, trim, accent, sensors and decal, and the frame's
own: the chosen one's swatches in its detail (a ◆ on those that come with a cosmetic on Elo Pros),
the draft drawn on the suit in its gantry (`paint_preview`) until PAINT pays for it. Its states are
the gallery's `suit*` scenes.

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
- The suit's console: light the chosen slot's part on the suit itself.
- The page's screens and menus, in the same spirit (`NOW.md`, §ui-rework).
