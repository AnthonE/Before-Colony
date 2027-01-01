//! The page around the game, as data: what it shows ([`View`], [`Init`], [`SettingsView`]) and
//! what the player asks of it ([`Cmd`]). Whoever draws it (the browser's `web/ui.js` today, a
//! desktop build's renderer tomorrow) draws these and sends these back; the game decides
//! everything else.
//!
//! The browser gets each as JSON in the field names below (`camelCase` for the view, `snake_case`
//! commands tagged by `cmd`), and `tests/page_contract.rs` reads `web/ui.js` to check that every
//! field the page reads is one this sends and every command it sends is one this takes: a field
//! renamed on one side fails the tests, not a playtest. `examples/page_gallery.rs` fills each
//! screen with made-up data for the page's gallery (`?gallery`), where every panel can be looked at
//! without playing to it.

use bc_sim::content::{PLAYABLE_ORDER, SpecialKind, frame, frame_designation, frame_name, weapon_name};
use serde::{Deserialize, Serialize};

use crate::controls::{BINDINGS, Group};
use crate::settings::{KNOBS, Kind, Settings};

/// Which screen the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    /// Callsign, frame, Launch.
    #[default]
    Title,
    /// The first dial and handshake.
    Connecting,
    /// In the world.
    Playing,
    /// The link dropped and is being redialed (the banner).
    Reconnecting,
    /// Down, waiting for the player (the title, with the reason).
    Failed,
}

/// Which modal panel is up, as the page draws it (the game's own `Panel` says which terminal).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelKind {
    #[default]
    None,
    Pause,
    Settings,
    /// A hangar terminal (`View::terminal` says which tab).
    Terminal,
}

/// What the page draws, sent whenever it changes.
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub screen: Screen,
    pub panel: PanelKind,
    /// The controls sheet (F1 or `?`) is up. It isn't modal: flying goes on under it.
    pub help: bool,
    /// Flying needs a click (the pointer isn't locked)...
    pub click_to_fly: bool,
    /// ...and the browser refused the last one.
    pub refused: bool,
    /// What the link screens say.
    pub message: String,
    pub retryable: bool,
    pub reload: bool,
    pub attempt: u32,
    /// Seconds to the next redial.
    pub retry_in: u32,
    /// A short message at the top of the screen, shown when its number moves.
    pub toast_seq: u32,
    pub toast: String,
    /// A first-flight hint (empty: none).
    pub hint: String,
    /// The wallet is being asked to sign the pilot in.
    pub signing: bool,
    pub signed_in: bool,
    /// At rest on or against a body: leaving now parks the suit there.
    pub parkable: bool,
    /// In the air over a body, in its grip.
    pub aloft: bool,
    /// The landmark hide spot the suit is in (empty: none).
    pub hide_spot: &'static str,
    pub survival: bool,
    /// The terminals' tab to open on (empty: no terminal is open).
    pub terminal: &'static str,
    /// Survival rules: `hangar`, `space`, `base`, `town`, or empty.
    pub place: &'static str,
    pub on_foot: bool,
    /// At the wheel in the town.
    pub driving: bool,
    /// A launch or homecoming is playing.
    pub sequence: bool,
    /// On foot: what the pilot can use where they stand, and their bay's line.
    pub prompt: String,
    pub bay_line: String,
    /// In the ring's town: the radar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radar: Option<Radar>,
    /// A sortie's news, shown large when its number moves (`news_bad`: in red).
    pub news_seq: u32,
    pub news: String,
    pub news_bad: bool,
    /// Only the colony's word, not the pilot's own news: smaller, out of the way.
    pub news_aside: bool,
    /// A sortie's payout sheet (`bc_econ::debrief`): its lines, what and credits, and its net.
    pub debrief_seq: u32,
    pub debrief: Vec<(String, i64)>,
    pub debrief_net: i64,
    /// The colony radio's line is open: the pilot is typing.
    pub chat: bool,
    /// The radio's latest lines, who and what, and how many have been heard.
    pub radio_seq: u32,
    pub radio: Vec<(String, String)>,
    /// Proximity voice's corner (`crate::voice`), while voice is on and there's something to say:
    /// the pilot on the air, the microphone asked for or refused, who's talking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceView>,
}

/// Proximity voice's corner of the page.
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceView {
    /// The pilot is talking now.
    pub on_air: bool,
    /// Over a suit's radio (in space), not through the air (on foot).
    pub radio: bool,
    /// The microphone: `off` (not asked for yet), `asking`, `on`, `denied`, `none` (no microphone),
    /// `busy`, `unsupported` (this browser can't encode voice) or `failed`.
    pub mic: &'static str,
    /// Who's talking now, by callsign (the muted aren't heard, nor shown).
    pub talking: Vec<String>,
}

/// A frame to launch in, on the title screen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FrameCard {
    pub slug: &'static str,
    pub name: &'static str,
    pub designation: &'static str,
    pub weapons: Vec<&'static str>,
    /// The special on the H key, in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub special: Option<&'static str>,
    pub orrery: bool,
}

/// A section of the controls sheet: its title and its rows, keys and what they do.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ControlGroup {
    pub title: &'static str,
    pub rows: Vec<(&'static str, &'static str)>,
}

/// The town's radar: what's round the pilot on the ring's floor, in metres from them (`x` across the
/// ring, `s` round it). The page draws it with the way they face up.
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
pub struct Radar {
    /// Which way they face (the walker's yaw), rad.
    pub yaw: f32,
    /// The blocks round them, `[x0, x1, s0, s1, kind]`: 0 built on, 1 a park, 2 a lift's square, 3 a
    /// site (frames going up, a key place's lot), 4 the canal's water.
    pub blocks: Vec<[f32; 5]>,
    /// The lifts' doors near, `[x, s]`.
    pub lifts: Vec<[f32; 2]>,
    /// The Watch's cars after them, `[x, s]`.
    pub watch: Vec<[f32; 2]>,
    /// The people hailing a ride, while they could take one, `[x, s]`.
    pub hailing: Vec<[f32; 2]>,
    /// Where they're bound, however far, `[x, s]`: their fare's square, or the nearest of those hailing,
    /// or the nearest lift home.
    pub goal: [f32; 2],
    /// The goal's a fare's, aboard or hailing.
    pub fare: bool,
}

/// Sent once: the frames to choose from, the controls sheet, and the pilot to prefill.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Init {
    pub frames: Vec<FrameCard>,
    pub controls: Vec<ControlGroup>,
    pub name: String,
    pub frame: String,
    pub autoplay: bool,
}

impl Init {
    pub fn new(name: String, frame: String, autoplay: bool) -> Self {
        Init { frames: frame_cards(), controls: control_groups(), name, frame, autoplay }
    }
}

/// The special on the H key, by name.
pub fn special_name(kind: SpecialKind) -> Option<&'static str> {
    match kind {
        SpecialKind::None => None,
        SpecialKind::Transform { .. } => Some("Aquila: changes into a fast cruiser form"),
        SpecialKind::Eclipse { .. } => Some("Eclipse: hides it from sensors"),
        SpecialKind::FullSalvo { .. } => Some("Full Salvo: every gun at once"),
        SpecialKind::MeleeMove { .. } => Some("Pincer Strike: the shield's claws"),
        SpecialKind::Ward { .. } => Some("Ward: a field no beam crosses"),
    }
}

pub fn frame_cards() -> Vec<FrameCard> {
    PLAYABLE_ORDER
        .iter()
        .map(|&f| {
            let spec = frame(f);
            FrameCard {
                slug: f.slug(),
                name: frame_name(f),
                designation: frame_designation(f),
                weapons: spec.loadout.iter().flatten().map(|m| weapon_name(m.weapon)).collect(),
                special: special_name(spec.special),
                orrery: spec.orrery,
            }
        })
        .collect()
}

pub fn control_groups() -> Vec<ControlGroup> {
    Group::ALL
        .iter()
        .map(|&g| ControlGroup {
            title: g.title(),
            rows: BINDINGS.iter().filter(|b| b.group == g).map(|b| (b.keys, b.action)).collect(),
        })
        .collect()
}

/// How a setting is changed on the panel.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SettingKind {
    Range { min: f32, max: f32, step: f32 },
    Toggle,
    Choice { choices: &'static [&'static str] },
}

/// One row of the settings panel, and its value as text.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SettingRow {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    #[serde(flatten)]
    pub kind: SettingKind,
    pub value: String,
}

/// The settings panel: its rows (`settings::KNOBS`) and their values.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SettingsView {
    pub rows: Vec<SettingRow>,
}

impl SettingsView {
    pub fn of(s: &Settings) -> Self {
        let rows = KNOBS
            .iter()
            .map(|k| SettingRow {
                key: k.key,
                label: k.label,
                group: k.group,
                kind: match k.kind {
                    Kind::Range { min, max, step } => SettingKind::Range { min, max, step },
                    Kind::Toggle => SettingKind::Toggle,
                    Kind::Choice(choices) => SettingKind::Choice { choices },
                },
                value: s.get(k.key).unwrap_or_default(),
            })
            .collect();
        SettingsView { rows }
    }
}

const fn yes() -> bool {
    true
}

/// A command from the page (or from keys it forwards, or from a test's or a playtest's hook), as
/// `{cmd: "<name>", ...fields}`. A field left out takes its default.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Cmd {
    /// Launch with this callsign and frame slug, signed in as `address` (a wallet on either chain,
    /// or an Elo Pros account) or as a guest (empty). `pass`: the Elo Pros pass that proves it, if
    /// that's how they signed in.
    Play {
        #[serde(default)]
        name: String,
        #[serde(default)]
        frame: String,
        #[serde(default)]
        address: String,
        #[serde(default)]
        pass: String,
    },
    /// Dial again (after a failure, or before the next scheduled redial).
    Retry,
    /// Stop connecting and go back to the title.
    Cancel,
    /// Close the pause menu and fly.
    Resume,
    /// Open the pause menu.
    Pause,
    /// Leave the world for the title screen.
    Disconnect,
    /// Esc: close whatever is on top, or open the pause menu.
    Back,
    /// F1 or `?`: show or hide the controls sheet (`None`: toggle).
    Help {
        #[serde(default)]
        show: Option<bool>,
    },
    /// Open (`true`, the default) or close the settings panel.
    Settings {
        #[serde(default = "yes")]
        show: bool,
    },
    /// A setting changed on the panel: its key and new value, as text.
    Set {
        #[serde(default)]
        key: String,
        #[serde(default)]
        value: String,
    },
    /// A menu sound: `click` or `confirm`.
    Sfx {
        #[serde(default)]
        cue: String,
    },
    /// Dev hook: drop the link as if the network had failed (tests the reconnect path).
    DropLink,
    /// Something asked of the hangar from one of its terminals (survival rules).
    Hangar { req: bc_econ::Request },
    /// A line for the colony's radio, typed on the page.
    Say {
        #[serde(default)]
        text: String,
    },
    /// Open (`true`) or close the radio's line.
    Chat {
        #[serde(default)]
        open: bool,
    },
    /// Dev hook, on foot: walk to a place in the bay or the town (by its slug).
    WalkTo {
        #[serde(default)]
        spot: String,
    },
    /// Dev hook, flying: keep the aim on the nearest hostile (headless browsers can't lock the
    /// pointer to aim with), or stop.
    AimHostile {
        #[serde(default)]
        on: bool,
    },
    /// Dev hook, flying: fly the suit (flight assist) to `up` metres over the middle of the `dock`,
    /// or stop (an empty `spot`).
    FlyTo {
        #[serde(default)]
        spot: String,
        #[serde(default)]
        up: f32,
    },
    /// Dev hook (the agents' playtests, `scripts/pt turn`): turn the eyes as the mouse would with
    /// the pointer locked, in degrees, yaw to the right and pitch up.
    Look {
        #[serde(default)]
        yaw: f32,
        #[serde(default)]
        pitch: f32,
    },
    /// Dev hook: use what's in view.
    Use,
    /// Dev hook: skip a launch or homecoming sequence.
    Skip,
    /// The suit's console: its tab open (`on`), and the view of the suit in its gantry the page's
    /// drag and wheel ask for (`bay::Refit`: `yaw` in radians round it, `zoom` 1 the whole suit).
    SuitView {
        #[serde(default)]
        on: bool,
        #[serde(default)]
        yaw: f32,
        #[serde(default)]
        zoom: f32,
    },
    /// F7 (or the menu's REPORT A BUG): the page's report composer is up (`open`: no keys reach the
    /// suit, and the pointer goes free) or has closed; and `shot`, take the frame now and hand it
    /// to the page (`window.bcReportShot`) to send with it.
    Report {
        #[serde(default)]
        open: bool,
        #[serde(default)]
        shot: bool,
    },
    /// The suit's console, on its paint: draw the suit in the gantry in this draft (none: as it
    /// stands). Only the look changes; painting it is a hangar request (`paint`).
    PaintPreview {
        #[serde(default)]
        paint: Option<bc_econ::livery::Paint>,
    },
}

impl Cmd {
    /// A command as the page wrote it, as JSON (`None`: not one this takes).
    pub fn parse(json: &str) -> Option<Cmd> {
        serde_json::from_str(json).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_parse_as_the_page_writes_them() {
        assert_eq!(Cmd::parse(r#"{"cmd":"resume"}"#), Some(Cmd::Resume));
        // Fields the command doesn't take are no reason to drop it.
        assert_eq!(Cmd::parse(r#"{"cmd":"use","x":1}"#), Some(Cmd::Use));
        assert_eq!(Cmd::parse(r#"{"cmd":"help"}"#), Some(Cmd::Help { show: None }));
        assert_eq!(Cmd::parse(r#"{"cmd":"help","show":false}"#), Some(Cmd::Help { show: Some(false) }));
        assert_eq!(Cmd::parse(r#"{"cmd":"settings"}"#), Some(Cmd::Settings { show: true }));
        assert_eq!(
            Cmd::parse(r#"{"cmd":"fly_to","spot":"dock","up":40}"#),
            Some(Cmd::FlyTo { spot: "dock".into(), up: 40.0 })
        );
        assert_eq!(
            Cmd::parse(r#"{"cmd":"suit_view","on":true,"yaw":0.5,"zoom":1.2}"#),
            Some(Cmd::SuitView { on: true, yaw: 0.5, zoom: 1.2 })
        );
        assert!(matches!(Cmd::parse(r#"{"cmd":"hangar","req":{"t":"sign"}}"#), Some(Cmd::Hangar { .. })));
        assert_eq!(
            Cmd::parse(r#"{"cmd":"report","open":true,"shot":true}"#),
            Some(Cmd::Report { open: true, shot: true })
        );
        assert_eq!(Cmd::parse(r#"{"cmd":"report"}"#), Some(Cmd::Report { open: false, shot: false }));
        assert_eq!(Cmd::parse(r#"{"cmd":"warp"}"#), None);
        assert_eq!(Cmd::parse("not json"), None);
    }

    #[test]
    fn the_view_is_sent_in_the_pages_names() {
        let v = View {
            screen: Screen::Playing,
            click_to_fly: true,
            radar: Some(Radar::default()),
            ..View::default()
        };
        let json = serde_json::to_value(&v).unwrap();
        assert_eq!(json["screen"], "playing");
        assert_eq!(json["panel"], "none");
        assert_eq!(json["clickToFly"], true);
        assert!(json["radar"].is_object());
        // Nothing to say is said by leaving it out.
        assert!(json.get("voice").is_none());
    }

    #[test]
    fn a_settings_row_says_its_kind_inline() {
        let v = SettingsView::of(&Settings::default());
        let json = serde_json::to_value(&v).unwrap();
        let rows = json["rows"].as_array().unwrap();
        assert_eq!(rows.len(), KNOBS.len());
        for r in rows {
            let kind = r["kind"].as_str().unwrap();
            assert!(matches!(kind, "range" | "toggle" | "choice"), "{r}");
            if kind == "range" {
                assert!(r["min"].is_number() && r["max"].is_number() && r["step"].is_number(), "{r}");
            }
            if kind == "choice" {
                assert!(r["choices"].is_array(), "{r}");
            }
            assert!(r["value"].is_string(), "{r}");
        }
    }
}
