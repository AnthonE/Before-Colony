//! The page's gallery (`?gallery` on the page, `web/gallery.js`): every screen and panel the page
//! draws, filled with made-up data that looks like the game's, so a change to the page's look can
//! be checked on all of it at once without playing to each one. `examples/page_gallery.rs` writes
//! it out as JSON (`scripts/build-web.sh` puts it in `web/dist/gallery.json`), the `gallery` e2e
//! suite photographs each scene, and `tests/page_contract.rs` checks every scene's view against
//! what the page reads.
//!
//! A scene is a [`View`] (what the game would send), with the hangar's word for the terminals' tabs.
//! A new screen or tab gets a scene here.

use bc_econ::exchange::{Exchange, LEVELS};
use bc_econ::faults::Faults;
use bc_econ::stores::PartUnit;
use bc_econ::wire::{HangarView, MarketView, Place};
use bc_econ::{Bay, Hangar, Item, Material, Ore, Side};
use bc_proto::{FrameId, Part};
use bc_sim::content::{ModuleKind, frame};
use serde::Serialize;
use serde_json::Value;

use crate::hangar::HangarState;
use crate::page::{Init, PanelKind, Screen, SettingsView, View};
use crate::settings::Settings;

/// One screen, as the game would have it.
#[derive(Clone, Debug, Serialize)]
pub struct Scene {
    /// Its name in the gallery (and its screenshot's file name).
    pub name: &'static str,
    /// What it is, in a line.
    pub about: &'static str,
    /// The page's element it shows (`#id`): the e2e suite checks it's visible.
    pub expect: &'static str,
    pub view: View,
    /// The hangar's word, for a terminal's tab (`terminal::hangar_json`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hangar: Option<Value>,
    /// The front screen's state the view doesn't carry (`bcUi.front`): the pane picked (`pane`), a
    /// download part-way (`loading`, a fraction, and its `line`), what the server says (`status`,
    /// as its `/status` would).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub front: Option<Value>,
    /// The suit console's open slot (`bcUi.suitSlot`): the page keeps it, the game never says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<&'static str>,
    /// Where the suit's parts are on the screen, as the game would say (`bcUi.marks`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marks: Option<Value>,
    /// The report composer (F7) open, its kind and what's typed (`bcUi.report`): the page's own, as
    /// the slot is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<Value>,
}

/// Everything the gallery shows.
#[derive(Clone, Debug, Serialize)]
pub struct Gallery {
    pub init: Init,
    pub settings: SettingsView,
    /// The terminals' catalogue (`terminal::catalogue`).
    pub catalogue: Value,
    pub scenes: Vec<Scene>,
}

/// A unix time to make the boards' clocks from.
const NOW: u64 = 1_790_000_000;
const ME: &str = "0x5e1f00000000000000000000000000000000c0de";

fn playing() -> View {
    View { screen: Screen::Playing, ..View::default() }
}

fn survival(place: &'static str) -> View {
    View {
        survival: true,
        signed_in: true,
        place,
        bay_line: "BAY 07 · 12,480 CR · PECKISH".into(),
        ..playing()
    }
}

fn scene(name: &'static str, about: &'static str, expect: &'static str, view: View) -> Scene {
    Scene { name, about, expect, view, hangar: None, front: None, slot: None, marks: None, report: None }
}

/// A server's `/status`, as much of it as the front screen reads: its rules and who's up.
fn status(survival: bool) -> Value {
    serde_json::json!({
        "mode": "game",
        "net": { "humans_active": 3, "agents_active": 2 },
        "game": {
            "rules": if survival { "survival" } else { "arcade" },
            "flight": "anime",
        },
    })
}

/// The front screen, on a pane, with a server's word.
fn front(name: &'static str, about: &'static str, expect: &'static str, front: Value) -> Scene {
    Scene { front: Some(front), ..scene(name, about, expect, View::default()) }
}

/// A pilot's hangar a few sorties in: the starter bay with ore and steel in its stores, a job at the
/// fabricator, the exchange with the colony's quotes and an order of theirs resting, and the Charter
/// Board's contracts.
fn hangar_state(place: Place) -> HangarState {
    hangar_state_with(place, |_| {})
}

/// [`hangar_state`], with the hangar changed by `tweak` first.
fn hangar_state_with(place: Place, tweak: impl Fn(&mut Hangar)) -> HangarState {
    let mut h = Hangar::starter();
    h.credits = 12_480;
    h.stores.add(Item::Ore(Ore::NickelIron), 18_400);
    h.stores.add(Item::Material(Material::Steel), 2_250);
    // For the suit's console: a spare head off a wreck, the beam rifle the starter came without,
    // a G-seat fitted and two more pieces of equipment for the torso's mounts.
    h.stores.add_part(PartUnit {
        line: FrameId::Argo,
        part: Part::Head,
        condition: 82,
        faults: Faults::default(),
    });
    if let Some(m) = frame(FrameId::Argo).loadout[0] {
        h.stores.add(Item::Weapon(m.weapon), 1);
    }
    for kind in [ModuleKind::GSeat, ModuleKind::CompositePlating, ModuleKind::CapacitorBank] {
        h.stores.add(Item::Module(kind), 1);
    }
    let _ = h.fit(Item::Module(ModuleKind::GSeat));
    let mut ex = Exchange::new();
    ex.seed_missing();
    let _ = ex.place(ME, Item::Ore(Ore::NickelIron), Side::Sell, 1_200, 4_000, 0, true);
    let watched = Item::Ore(Ore::NickelIron);
    let mut board = bc_econ::charter::Board::new();
    board.tick(NOW, &ex);
    tweak(&mut h);
    HangarState {
        place: Some(place),
        bay: 7,
        view: Some(HangarView::of(&h, NOW)),
        market: Some(MarketView::of(&ex, &ME.to_string())),
        charter: Some(board.view(ME, NOW)),
        book: Some((ex.depth(watched, LEVELS), ex.history(watched))),
        // Forty minutes of food left in them: time for the kitchen.
        body: Some(bc_econ::body::BodyView {
            fed: bc_sim::content::body::Fed::Peckish,
            food_s: 40 * 60,
            well_fed_s: 0,
        }),
        ..HangarState::default()
    }
}

/// The terminal's word, with a line or two in its log.
fn hangar() -> Value {
    let log =
        [("MADE 2 × STEEL".to_string(), true), ("not enough nickel-iron for 6 batches".to_string(), false)]
            .into_iter()
            .collect();
    crate::terminal::hangar_json(&hangar_state(Place::Hangar), &log, bc_proto::Faction::Colonies)
}

/// The suit's console, open on `slot`, with the bay as `tweak` leaves it.
fn suit(name: &'static str, about: &'static str, slot: &'static str, tweak: fn(&mut Hangar)) -> Scene {
    let log = [("FITTED G-SEAT".to_string(), true)].into_iter().collect();
    let state = hangar_state_with(Place::Hangar, tweak);
    Scene {
        slot: Some(slot),
        marks: Some(serde_json::json!({
            "head": [0.5, 0.37],
            "torso": [0.5, 0.45],
            "arm_r": [0.445, 0.5],
            "arm_l": [0.555, 0.5],
            "legs": [0.47, 0.7],
            "backpack": [0.53, 0.38],
        })),
        hangar: Some(crate::terminal::hangar_json(&state, &log, bc_proto::Faction::Colonies)),
        ..terminal(name, about, "suit")
    }
}

fn terminal(name: &'static str, about: &'static str, tab: &'static str) -> Scene {
    let view = View { panel: PanelKind::Terminal, terminal: tab, on_foot: true, ..survival("hangar") };
    Scene {
        name,
        about,
        expect: "#terminal",
        view,
        hangar: Some(hangar()),
        front: None,
        slot: None,
        marks: None,
        report: None,
    }
}

pub fn gallery() -> Gallery {
    let paused = |v: View| View { panel: PanelKind::Pause, ..v };
    let scenes = vec![
        front(
            "title",
            "The front screen, arcade rules: who you fly as, the callsign, the server, the suits, LAUNCH.",
            "#launch",
            serde_json::json!({ "pane": "play", "status": status(false) }),
        ),
        front(
            "title-loading",
            "The front screen while the game downloads: LAUNCH fills.",
            "#launch",
            serde_json::json!({
                "pane": "play",
                "status": status(false),
                "loading": 0.42,
                "line": "fetching the webgl2 client · 16.1 MB",
            }),
        ),
        front(
            "title-survival",
            "The front screen, survival rules: no suit to pick, an Arrival's worn-out Argo.",
            "#launch",
            serde_json::json!({ "pane": "play", "status": status(true) }),
        ),
        front(
            "title-down",
            "The front screen with a server that doesn't answer.",
            "#server-row",
            serde_json::json!({ "pane": "play", "status": null }),
        ),
        front(
            "title-colony",
            "THE COLONY: the setting, and the sector now.",
            "#colony-now",
            serde_json::json!({ "pane": "colony", "status": status(true) }),
        ),
        front(
            "title-controls",
            "CONTROLS on the front screen.",
            "#front-controls",
            serde_json::json!({ "pane": "controls", "status": status(false) }),
        ),
        scene(
            "connecting",
            "The first dial.",
            "#link",
            View { screen: Screen::Connecting, ..View::default() },
        ),
        scene(
            "signing",
            "Asking the wallet to sign the pilot in.",
            "#link",
            View { screen: Screen::Connecting, signing: true, ..View::default() },
        ),
        scene(
            "failed-retry",
            "The dial failed, and can be tried again.",
            "#link",
            View {
                screen: Screen::Failed,
                message: "Can't reach the server: no route to the sector.".into(),
                retryable: true,
                ..View::default()
            },
        ),
        scene(
            "failed-reload",
            "The page is older than the server: it has to be reloaded.",
            "#reload",
            View {
                screen: Screen::Failed,
                message: "The server speaks a newer protocol than this page. Reload it to fly.".into(),
                reload: true,
                ..View::default()
            },
        ),
        scene(
            "reconnecting",
            "The link dropped mid-flight: the banner, redialing.",
            "#banner",
            View { screen: Screen::Reconnecting, attempt: 2, retry_in: 3, ..playing() },
        ),
        scene(
            "click-to-fly",
            "In the world, the pointer not locked yet.",
            "#prompt",
            View { click_to_fly: true, ..playing() },
        ),
        scene(
            "hint",
            "A first-flight hint.",
            "#hint",
            View { hint: "W A S D and Space / C thrust. The mouse aims; Q / E roll.".into(), ..playing() },
        ),
        scene(
            "toast",
            "A short message at the top.",
            "#toast",
            View { toast_seq: 1, toast: "COURSE SET: FORNAX · AFT WELL".into(), ..playing() },
        ),
        scene(
            "news-debrief",
            "A sortie's news and its payout sheet.",
            "#debrief",
            View {
                news_seq: 1,
                news: "BACK IN THE BAY · 3 KILLS · 1.8 T OF SALVAGE".into(),
                debrief_seq: 1,
                debrief: vec![
                    ("Kills (3)".into(), 1_500),
                    ("Salvage sold to the colony (1.8 t)".into(), 2_340),
                    ("Rounds and munitions".into(), -420),
                    ("Repairs".into(), -610),
                ],
                debrief_net: 2_810,
                ..survival("hangar")
            },
        ),
        scene(
            "news-lost",
            "A suit lost: the news in red.",
            "#news",
            View {
                news_seq: 1,
                news: "SUIT LOST · ITS WRECK IS OUT THERE".into(),
                news_bad: true,
                ..playing()
            },
        ),
        scene("pause-guest", "The menu, flying as a guest.", "#pause", paused(playing())),
        scene(
            "pause-parked",
            "The menu, signed in and at rest on a body.",
            "#pause",
            paused(View { signed_in: true, parkable: true, ..playing() }),
        ),
        scene(
            "pause-hidden",
            "The menu, signed in and in a hide spot.",
            "#pause",
            paused(View {
                signed_in: true,
                hide_spot: "THE AFT WELL",
                survival: true,
                place: "space",
                ..playing()
            }),
        ),
        scene(
            "pause-town",
            "The menu, on foot in the town.",
            "#pause",
            paused(View { on_foot: true, ..survival("town") }),
        ),
        scene("help", "The controls sheet, flying.", "#help", View { help: true, ..playing() }),
        Scene {
            report: Some(serde_json::json!({
                "kind": "world",
                "words": "the lamp post by Hub Gate's lift floats a hand above the kerb",
            })),
            ..scene("report", "F7: the report composer, a line typed.", "#report", survival("town"))
        },
        scene(
            "settings",
            "The settings panel, from the menu.",
            "#settings",
            View { panel: PanelKind::Settings, ..playing() },
        ),
        scene(
            "radio",
            "The colony's radio, its line open.",
            "#chat",
            View {
                chat: true,
                radio_seq: 3,
                radio: vec![
                    ("KESTREL".into(), "anyone selling steel? paying 2k a tonne".into()),
                    ("VEGA-7".into(), "on the book at 1,950".into()),
                    ("COLONY".into(), "THE SPOKES' LIFTS ARE RUNNING AGAIN".into()),
                ],
                ..survival("town")
            },
        ),
        scene(
            "voice",
            "Proximity voice's corner: talking in the town, with two people near talking too.",
            "#voice",
            View {
                on_foot: true,
                voice: Some(crate::page::VoiceView {
                    on_air: true,
                    radio: false,
                    mic: "on",
                    talking: vec!["KESTREL".into(), "VEGA-7".into()],
                }),
                ..survival("town")
            },
        ),
        scene(
            "voice-radio",
            "Proximity voice in a suit: someone on the radio, and the microphone not allowed.",
            "#voice",
            View {
                voice: Some(crate::page::VoiceView {
                    on_air: false,
                    radio: true,
                    mic: "denied",
                    talking: vec!["MAREN ASH".into()],
                }),
                ..survival("space")
            },
        ),
        scene(
            "on-foot",
            "On foot in the bay, at a terminal.",
            "#use",
            View { on_foot: true, prompt: "E  FABRICATOR".into(), ..survival("hangar") },
        ),
        terminal("fabricator", "The bay's fabricator.", "fabricator"),
        terminal("stores", "The bay's stores.", "stores"),
        suit(
            "suit",
            "The suit's console on its torso: the radiators to overhaul, its parts' armour.",
            "torso",
            |_| {},
        ),
        suit("suit-head", "The suit's console on its head, a spare in the stores.", "head", |_| {}),
        suit(
            "suit-weapons",
            "The suit's console on its weapons: the beam rifle to fit, how each fires.",
            "weapons",
            |_| {},
        ),
        suit(
            "suit-equipment",
            "The suit's console on its equipment: a G-seat fitted, two to swap in.",
            "equipment",
            |_| {},
        ),
        suit(
            "suit-service",
            "The suit's console on its service: propellant, wear, repair all.",
            "service",
            |_| {},
        ),
        suit(
            "suit-paint",
            "The suit's console on its paint: black glass and gunmetal (Coalsack, in the wallet), the Ring on its shoulder, and the swatches that come with the rest.",
            "paint",
            |h| {
                use bc_sim::content::cosmetics::{Cosmetic, default_livery, paint};
                h.cosmetics = Cosmetic::Coalsack.bit();
                let own = default_livery(FrameId::Argo, bc_proto::Faction::Colonies);
                let p = bc_econ::livery::Paint {
                    body: paint::GLASS,
                    trim: paint::GUNMETAL,
                    decal: 1,
                    ..bc_econ::livery::Paint::of(own, 0)
                };
                let _ = h.paint(p, own);
            },
        ),
        suit(
            "suit-mend",
            "The suit's console after a hard sortie: no legs or right arm, the left in rags, and what the crew ask to mend it.",
            "legs",
            |h| {
                if let Bay::Docked { suit } = &mut h.bay {
                    suit.mounts[0] = true;
                    h.trim = Some(suit.clone());
                    suit.parts[Part::Legs as usize] = None;
                    suit.parts[Part::ArmR as usize] = None;
                    suit.parts[Part::ArmL as usize] = Some(5);
                    suit.mounts[0] = false;
                }
            },
        ),
        suit("suit-empty", "The suit's console with the gantry empty.", "torso", |h| {
            let _ = h.dismantle();
        }),
        suit("suit-out", "The suit's console with the suit out in the sector.", "torso", |h| {
            if let Bay::Docked { suit } = std::mem::take(&mut h.bay) {
                h.bay = Bay::Out { suit };
            }
        }),
        terminal("exchange", "The Colony Exchange, from the bay's terminal.", "exchange"),
        terminal("charter", "The Charter Board's tab.", "charter"),
        terminal("menu", "The kitchen: the staff's dishes, and how fed the pilot is.", "menu"),
    ];
    Gallery {
        init: Init::new("VEGA-7".into(), String::new(), false),
        settings: SettingsView::of(&Settings::default()),
        catalogue: crate::terminal::catalogue(),
        scenes,
    }
}
