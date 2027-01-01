//! The HUD's marks on the world: the crosshair, corners round the suits in view and markers on
//! missiles tracking you, chevrons at the view's edge on what's off it, the kill feed, and cautions in a
//! hazard-striped banner. In the page's fonts (`UiFont`) and palette (`bc_client_core::palette`,
//! `docs/UI.md`).
//!
//! And what the suit's instruments show, read off the suit ([`update_hud`] and [`update_marks`] fill the
//! `instruments::Readings`): drawn on the cockpit's dash from the seat (`instruments`), and round the
//! sight from outside (`sight`).
//!
//! The crosshair is the aim. A weapon bears only within its mount's reach of the body's axis (a
//! hand's 50°, Aquila's nose 2°), so while the suit is still turning onto the aim the crosshair
//! dims and a second marker shows where the primary weapon would fire. The velocity vector shows
//! which way the suit is drifting (`-o-`), or, moving backwards, the way it's drifting from
//! (`-x-`): relative to the body it's on, or to a landmark within 2 km.
//!
//! The bodies: a landmark within 3 km is named with its range and range rate (negative closing),
//! relative to its surface, and its hide spots marked (`<>`, from compiled content: they never say who is in one).
//! With the grip armed, a landing ring `( _ )` sits on the surface the suit is coming in on, green
//! when the next tick would catch it (the simulation's own test). On a body the flight panel says
//! how the suit stands, and its speed is over the body; the alerts say how well hidden it is.

use bc_client_core::holdup::{Holdup, drain, holdup};
use bc_client_core::instruments::{self, Dial, Fight, Gauge, Row, Target, Tone};
use bc_client_core::palette;
use bc_client_core::surface::{LetGo, SurfaceHint, let_go, lifted_off, range_rate, surface_hint};
use bc_client_core::tags::{self, Seen, Shown, Tag};
use bc_client_core::world::ObjectMotion;
use bc_client_core::{ClientCore, FeedLine};
use bc_proto::buttons::{FIRE_PRIMARY, FIRE_SECONDARY, FLIGHT_ASSIST, GRIP, MELEE, MODE};
use bc_proto::snapshot::{DOOM_STEP, IMPACT_MAX, TARGET_STAGGERED, cover, ent_flags, orrery_mode, own_flags};
use bc_proto::{ChunkKind, NO_CHUNK, NO_SLOT, OwnState, Part, PilotKind};
use bc_sim::bodies::Body;
use bc_sim::chunks;
use bc_sim::content::kits::CRASH_TICKS;
use bc_sim::content::landmarks::LANDMARKS;
use bc_sim::content::salvage::{CATCH_SPEED, DOCK_CENTER, PRICE, REACH, hold_kg, material};
use bc_sim::content::systems::{DAMAGED, FAILED};
use bc_sim::content::{
    ArmSlot, FrameSpec, PLAYABLE_ORDER, SpecialKind, WeaponClass, frame, frame_name, weapon, weapon_name,
};
use bc_sim::content::{Kit, Kits, System, Systems};
use bc_sim::ground::{Footing, STANCE};
use bc_sim::orrery::fire_control::intercept;
use bc_sim::orrery::hypotheses::Maneuver;
use bc_sim::sim::LURK_SETTLE_TICKS;
use bevy::prelude::*;
use bevy::text::LetterSpacing;

use bc_model::cockpit::{DASH_TOP, RAIL_FOOT};
use bevy::ui_render::prelude::MaterialNode;

use crate::camera::{Chase, MainCamera};
use crate::input::{Aim, Controls};
use crate::instruments::{Instruments, Place, Readings, TextSize, spawn_instruments};
use crate::net::{GameClient, now_s};
use crate::sight::{Covers, FocusAt, PLATE, Sight, SightAt, spawn_sight};
use crate::suits_vis::pilot_tag;
use crate::ui_panel::{GLASS, PanelMaterial, TICK};
use crate::view::DrawnBodies;

const fn colour(hex: palette::Hex) -> Color {
    let [r, g, b] = hex.srgb();
    Color::srgb(r, g, b)
}

pub(crate) const CYAN: Color = colour(palette::CYAN);
pub(crate) const AMBER: Color = colour(palette::AMBER);
pub(crate) const RED: Color = colour(palette::RED);
pub(crate) const GREEN: Color = colour(palette::GREEN);
pub(crate) const ORRERY_PINK: Color = colour(palette::PINK);
pub(crate) const WHITE: Color = colour(palette::WHITE);
/// Target brackets on suits, then markers on missiles tracking the pilot.
const BRACKETS: usize = 24;
const MISSILE_MARKERS: usize = 8;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum HudText {
    Status,
    Feed,
    Alert,
}

/// The HUD's root: shown only in the world.
#[derive(Component)]
pub struct HudRoot;

/// The screen marker on the chunk nearest the free hand.
#[derive(Component)]
pub struct GrabMarker;
/// The screen marker on the colony's dock (while there is something to sell).
#[derive(Component)]
pub struct DockMarker;
/// Where the primary weapon would fire, while the aim is beyond its reach.
#[derive(Component)]
pub struct BoreMarker;
/// The velocity vector.
#[derive(Component)]
pub struct VelocityMarker;
/// The landing ring: where the armed grip would land the suit.
#[derive(Component)]
pub struct LandingMarker;
/// A landmark's name, range and range rate (negative closing), while it's near.
#[derive(Component)]
pub struct LandmarkMarker(u8);
/// A hide spot: which landmark's, and which of its spots.
#[derive(Component)]
pub struct HideMarker(u8, u8);

/// A landmark is named, and its hide spots marked, within this range of its surface (m).
const LANDMARK_NEAR: f32 = 3_000.0;
/// Two marks this near each other are of one place, m: one name will do.
const SAME_SPOT: f32 = 120.0;
/// The velocity vector is taken relative to a landmark within this range of its surface (m).
const RELATIVE_NEAR: f32 = 2_000.0;
/// With the grip armed this close to the colony's hull (m), the HUD says it can't grip there.
const HULL_NEAR: f32 = 500.0;
/// How long the HUD says the grip lost its hold (s), and that a hider was seen (s).
const LOST_SECS: f64 = 3.0;
const SEEN_SECS: f64 = 5.0;
/// Pale blue, for COLD; grey, for what's merely possible.
const PALE_BLUE: Color = Color::srgb(0.55, 0.72, 1.0);
const GREY: Color = Color::srgb(0.62, 0.66, 0.7);

/// The own suit and the bodies, as predicted: how it stands, what it could land on, which hide
/// spot it's in. What the HUD, the hints and the pause menu say of it.
#[derive(Clone, Copy, Debug)]
pub struct Footed {
    pub footing: Footing,
    pub body: Body,
    /// How high its origin rides over the ground, m.
    pub stance: f32,
    /// The hide spot it stands in.
    pub spot: Option<&'static str>,
    /// Flying: the surface its grip, armed, would land it on (the landing ring).
    pub hint: Option<SurfaceHint>,
    /// Flying within a kilometre of a surface it could land on.
    pub near: bool,
}

/// How the own suit stands with respect to the bodies, as predicted after the newest command;
/// what it could land on is the simulation's test for the next tick.
pub fn footed(core: &ClientCore) -> Footed {
    let p = &core.predict;
    let m = p.mover();
    let bodies = p.bodies(p.tick + 1);
    let spot = match (m.footing, m.anchor.body) {
        (Footing::Grounded, b @ Body::Landmark(k)) => bodies
            .hide_spot_of(b, m.anchor.local)
            .and_then(|s| p.landmarks().get(usize::from(k))?.hides.get(usize::from(s)))
            .map(|h| h.name),
        _ => None,
    };
    let flying = m.footing == Footing::Free && core.world.own.is_some_and(|o| o.alive);
    Footed {
        footing: m.footing,
        body: m.anchor.body,
        stance: m.anchor.stance,
        spot,
        hint: if flying { surface_hint(&bodies, &m.flight) } else { None },
        near: flying && bodies.nearest_grippable(&m.flight, 1_000.0, f32::INFINITY, f32::INFINITY).is_some(),
    }
}

/// The hide spot the own suit is in, as the server last had it: its name.
pub fn hide_spot(core: &ClientCore) -> Option<&'static str> {
    let own = core.world.own_sent()?;
    let s = own.surface.filter(|s| s.footing == bc_proto::snapshot::footing::GROUNDED)?;
    let bc_proto::BodyRef::Landmark(k) = s.body else { return None };
    let def = core.world.bodies.landmarks().get(usize::from(k))?;
    // The body's frame (the own state on a body is in it), as `Bodies::hide_spot_of` has it.
    def.hides.iter().find(|h| (own.pos - h.center).length() <= h.radius).map(|h| h.name)
}

/// How far a point is outside the colony's ring (m; negative in it).
fn off_the_hull(p: Vec3) -> f32 {
    bc_sim::world::colony_clearance(p)
}

/// What the HUD remembers of hiding between frames.
#[derive(Default)]
pub struct Lurk {
    cover: u8,
    /// When the own suit began to settle into hiding (s).
    settling: Option<f64>,
    /// Seen (it fired, or was hit, while settled) until then (s).
    seen_until: f64,
    hits_taken: u32,
    /// How it stood last frame and on what, and when the grip last lost its hold (s).
    footing: Option<(Footing, Body)>,
    lost_at: Option<f64>,
}

/// The velocity vector's colour, and the speed below which it isn't shown (m/s).
const PALE_GREEN: Color = Color::srgb(0.75, 1.0, 0.85);
const DRIFT: f32 = 2.0;

/// Credits seen last frame, and the last sale: (amount, when).
#[derive(Default)]
pub struct Sales {
    credits: Option<u32>,
    last: Option<(u32, f64)>,
}

const ORES: [&str; 4] = ["NI-FE", "TITANIUM", "VOLATILES", "EXOTICS"];

/// A chunk's name on the HUD.
fn chunk_name(kind: ChunkKind) -> String {
    match kind {
        ChunkKind::Ore { ore } => format!("{} ORE", ORES[usize::from(ore) % 4]),
        ChunkKind::Limb { frame: f, part, .. } => {
            let part = ["HEAD", "TORSO", "L-ARM", "R-ARM", "LEGS", "BACKPACK"][part as usize];
            format!("{} {part}", frame_name(f).to_uppercase())
        }
        ChunkKind::Hulk { frame: f, .. } => format!("{} HULK", frame_name(f).to_uppercase()),
    }
}

fn tonnes(kg: u32) -> String {
    if kg < 1_000 { format!("{kg} kg") } else { format!("{:.1} t", kg as f32 / 1_000.0) }
}

#[derive(Component)]
pub struct Reticle;

/// The hit marker round the reticle: four ticks that flash as a shot of the pilot's lands.
#[derive(Component)]
pub struct HitMarker;

/// How long the hit marker shows, s.
const HIT_MARKER_S: f64 = 0.22;

/// A rung of the pitch ladder (its pitch, degrees; 0 the horizon), drawn in the cockpit where
/// there's a down: on a body.
#[derive(Component)]
pub struct Rung(i8);

/// The ladder's rungs, degrees.
const RUNGS: [i8; 9] = [-40, -30, -20, -10, 0, 10, 20, 30, 40];
/// A gun's spread: a ring round the crosshair that its shots land within.
#[derive(Component)]
pub struct SpreadRing;
#[derive(Component)]
pub struct LeadMarker;
#[derive(Component)]
pub struct Bracket(usize);

/// The fonts the HUD (and the page) is set in (`web/fonts`, SIL OFL): Share Tech Mono for readouts
/// and numbers, Chakra Petch for the panels' labels and the cautions.
#[derive(Resource, Clone)]
pub struct UiFont {
    pub mono: Handle<Font>,
    pub label: Handle<Font>,
}

impl UiFont {
    /// Adds the fonts the page loads to the app's fonts.
    pub fn load(fonts: &mut Assets<Font>) -> Self {
        let mono = include_bytes!("../../../web/fonts/ShareTechMono-Regular.ttf");
        let label = include_bytes!("../../../web/fonts/ChakraPetch-SemiBold.ttf");
        Self {
            mono: fonts.add(Font::from_bytes(mono.to_vec())),
            label: fonts.add(Font::from_bytes(label.to_vec())),
        }
    }

    /// Readouts.
    pub fn text(&self, size: f32) -> TextFont {
        TextFont { font: self.mono.clone().into(), font_size: FontSize::Px(size), ..default() }
    }

    /// Labels and cautions.
    pub fn heading(&self, size: f32) -> TextFont {
        TextFont { font: self.label.clone().into(), font_size: FontSize::Px(size), ..default() }
    }
}

/// Glyphs Share Tech Mono hasn't (the objectives' ◆, which the signs over the doors draw in Chakra
/// Petch) come from Chakra Petch rather than as empty boxes. Parley falls back by script, so Chakra
/// Petch is the fallback for Latin and for the signs and digits between (Common). Once, when Bevy
/// has registered the fonts; the text laid out before then is laid out again.
pub fn glyph_fallback(
    font: Res<UiFont>,
    fonts: Res<Assets<Font>>,
    mut cx: ResMut<bevy::text::FontCx>,
    mut texts: Query<&mut TextFont>,
    mut done: Local<bool>,
) {
    use parley::fontique::{FallbackKey, Script};
    if *done {
        return;
    }
    let Some(alias) = fonts.get(&font.label).map(|f| f.alias.as_str()).filter(|a| !a.is_empty()) else {
        return;
    };
    let Some(chakra) = cx.collection.family_id(alias) else { return };
    for script in [*b"Latn", *b"Zyyy"] {
        cx.collection
            .append_fallbacks(FallbackKey::new(Script::from_bytes(script), None), std::iter::once(chakra));
    }
    for mut text in &mut texts {
        text.set_changed();
    }
    *done = true;
}

/// A soft shadow under HUD text, so it reads over anything bright.
pub const SHADOW: TextShadow =
    TextShadow { offset: Vec2::new(1.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.75) };

fn label(
    font: &UiFont,
    size: f32,
    color: Color,
    node: Node,
) -> (Text, TextFont, TextColor, TextShadow, Node) {
    (Text::new(""), font.text(size), TextColor(color), SHADOW, node)
}

/// A full-width row at `top`, centring what's in it.
fn banner(top: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        top,
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

/// Centres a node on its `left`/`top` point (a symbol on the spot it marks).
fn centred() -> UiTransform {
    UiTransform { translation: Val2::percent(-50.0, -50.0), ..default() }
}

fn abs(left: Option<f32>, right: Option<f32>, top: Option<f32>, bottom: Option<f32>) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: left.map_or(Val::Auto, Val::Px),
        right: right.map_or(Val::Auto, Val::Px),
        top: top.map_or(Val::Auto, Val::Px),
        bottom: bottom.map_or(Val::Auto, Val::Px),
        ..default()
    }
}

/// A label over a point in the world (a marker's, the objective's, the course's) that keeps out of
/// the panels over the view ([`keep_clear_of_panels`]).
#[derive(Component)]
pub struct ClearOfPanels;

/// The caution banner the alerts come up in, and where it stands.
#[derive(Component)]
pub struct Caution;
#[derive(Component)]
pub struct CautionAt;

/// A target bracket's corners and its tag (by the bracket's index).
#[derive(Component)]
pub struct BracketCorner(usize);
#[derive(Component)]
pub struct BracketTag(usize);

/// A marker at the edge of the view on something off it: a hostile close by, whoever is locking
/// on to the pilot, a missile tracking them.
#[derive(Component)]
pub struct EdgeMarker(usize);
const EDGE_MARKERS: usize = 12;

/// The looks the HUD's panels and cautions are drawn with.
#[derive(Resource, Clone)]
pub struct HudLooks {
    caution: Handle<PanelMaterial>,
    notice: Handle<PanelMaterial>,
}

impl HudLooks {
    pub fn new(panels: &mut Assets<PanelMaterial>) -> Self {
        Self {
            caution: panels.add(PanelMaterial::stripes(AMBER, INK, 6.0)),
            notice: panels.add(PanelMaterial::glass(GLASS, TICK)),
        }
    }
}

/// A link slower than this (ms) is said.
const SLOW_PING: f64 = 200.0;

/// The panels' labels.
pub(crate) const LABEL: Color = colour(palette::LABEL);
pub(crate) const INK: Color = colour(palette::INK);

fn corner(i: usize, left: bool, top: bool) -> impl Bundle {
    let b = Val::Px(2.0);
    (
        BracketCorner(i),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(9.0),
            height: Val::Px(9.0),
            left: if left { Val::Px(0.0) } else { Val::Auto },
            right: if left { Val::Auto } else { Val::Px(0.0) },
            top: if top { Val::Px(0.0) } else { Val::Auto },
            bottom: if top { Val::Auto } else { Val::Px(0.0) },
            border: UiRect {
                left: if left { b } else { Val::Px(0.0) },
                right: if left { Val::Px(0.0) } else { b },
                top: if top { b } else { Val::Px(0.0) },
                bottom: if top { Val::Px(0.0) } else { b },
            },
            ..default()
        },
        BorderColor::all(AMBER),
    )
}

pub fn setup_hud(mut commands: Commands, font: Res<UiFont>, mut panels: ResMut<Assets<PanelMaterial>>) {
    let f = &*font;
    let looks = HudLooks::new(&mut panels);
    commands.insert_resource(looks.clone());
    // What's drawn over the view: the reticle and markers, target corners, cautions, the link.
    commands
        .spawn((
            HudRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((HudText::Status, label(f, 11.0, LABEL, abs(Some(14.0), None, Some(10.0), None))));
            // (On a plate: over the colony's lit floor it couldn't be read.)
            p.spawn((
                HudText::Feed,
                label(f, 12.0, AMBER, abs(None, Some(14.0), Some(10.0), None)),
                BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.88)),
            ));
            p.spawn((
                GrabMarker,
                ClearOfPanels,
                label(f, 13.0, GREEN, abs(Some(0.0), None, Some(0.0), None)),
                Visibility::Hidden,
            ));
            p.spawn((
                DockMarker,
                ClearOfPanels,
                label(f, 13.0, AMBER, abs(Some(0.0), None, Some(0.0), None)),
                Visibility::Hidden,
            ));
            p.spawn((
                BoreMarker,
                label(f, 18.0, CYAN, abs(Some(0.0), None, Some(0.0), None)),
                centred(),
                Visibility::Hidden,
            ));
            p.spawn((
                VelocityMarker,
                label(f, 16.0, PALE_GREEN, abs(Some(0.0), None, Some(0.0), None)),
                centred(),
                Visibility::Hidden,
            ));
            p.spawn((
                LandingMarker,
                label(f, 18.0, GREEN, abs(Some(0.0), None, Some(0.0), None)),
                Visibility::Hidden,
            ));
            for (k, def) in LANDMARKS.iter().enumerate() {
                p.spawn((
                    LandmarkMarker(k as u8),
                    ClearOfPanels,
                    label(f, 13.0, CYAN, abs(Some(0.0), None, Some(0.0), None)),
                    Visibility::Hidden,
                ));
                for i in 0..def.hides.len() {
                    p.spawn((
                        HideMarker(k as u8, i as u8),
                        ClearOfPanels,
                        label(f, 12.0, AMBER, abs(Some(0.0), None, Some(0.0), None)),
                        Visibility::Hidden,
                    ));
                }
            }
            // Cautions, centred under the sight: hazard stripes round a dark plate.
            p.spawn((CautionAt, banner(Val::Percent(69.0)))).with_children(|row| {
                row.spawn((
                    Caution,
                    Covers,
                    Node { padding: UiRect::all(Val::Px(5.0)), ..default() },
                    MaterialNode(looks.caution.clone()),
                    Visibility::Hidden,
                ))
                .with_children(|b| {
                    b.spawn((
                        Node { padding: UiRect::axes(Val::Px(18.0), Val::Px(5.0)), ..default() },
                        BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.97)),
                    ))
                    .with_children(|t| {
                        t.spawn((
                            HudText::Alert,
                            Text::new(""),
                            f.heading(21.0),
                            TextSize(Place::Sight, 21.0),
                            TextColor(RED),
                            SHADOW,
                            TextLayout::justify(Justify::Center),
                            LetterSpacing::Px(3.0),
                        ));
                    });
                });
            });
            p.spawn((
                Reticle,
                label(
                    f,
                    26.0,
                    CYAN,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(50.0),
                        top: Val::Percent(50.0),
                        ..default()
                    },
                ),
                centred(),
            ));
            for pitch in RUNGS {
                let horizon = pitch == 0;
                p.spawn((
                    Rung(pitch),
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(if horizon { 420.0 } else { 90.0 }),
                        height: Val::Px(if horizon { 2.0 } else { 1.0 }),
                        ..default()
                    },
                    centred(),
                    BackgroundColor(if horizon {
                        Color::srgba(0.55, 0.92, 1.0, 0.55)
                    } else {
                        Color::srgba(0.55, 0.92, 1.0, 0.3)
                    }),
                    Visibility::Hidden,
                ));
            }
            p.spawn((
                HitMarker,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    width: Val::Px(0.0),
                    height: Val::Px(0.0),
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|m| {
                for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    m.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(x * 11.0 - 6.0),
                            top: Val::Px(y * 11.0 - 1.5),
                            width: Val::Px(12.0),
                            height: Val::Px(3.0),
                            ..default()
                        },
                        UiTransform {
                            rotation: Rot2::radians(if x * y > 0.0 { 0.785 } else { -0.785 }),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(1.0, 0.95, 0.85)),
                    ));
                }
            });
            p.spawn((
                SpreadRing,
                Node {
                    position_type: PositionType::Absolute,
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BorderColor::all(Color::srgba(0.55, 0.92, 1.0, 0.45)),
                Visibility::Hidden,
            ));
            p.spawn((
                LeadMarker,
                label(f, 16.0, ORRERY_PINK, abs(Some(0.0), None, Some(0.0), None)),
                Visibility::Hidden,
            ));
            // Target corners, each with its tag to the right.
            for i in 0..BRACKETS + MISSILE_MARKERS {
                let size = if i < BRACKETS { BRACKET } else { 20.0 };
                p.spawn((
                    Bracket(i),
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(size),
                        height: Val::Px(size),
                        ..default()
                    },
                    centred(),
                    Visibility::Hidden,
                ))
                .with_children(|b| {
                    for (left, top) in [(true, true), (false, true), (true, false), (false, false)] {
                        b.spawn(corner(i, left, top));
                    }
                    b.spawn((
                        BracketTag(i),
                        Text::new(""),
                        TextLayout::default().with_no_wrap(),
                        f.heading(12.0),
                        TextColor(AMBER),
                        SHADOW,
                        // (A dark plate behind it: over a beam or a sunlit hull the words would wash out.)
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(size + 5.0),
                            top: Val::Px(-2.0),
                            padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                            display: Display::None,
                            ..default()
                        },
                        BackgroundColor(PLATE),
                        Covers,
                    ));
                });
            }
            // Chevrons at the edge of the view, pointing at what's off it.
            for i in 0..EDGE_MARKERS {
                p.spawn((
                    EdgeMarker(i),
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(14.0),
                        height: Val::Px(14.0),
                        border: UiRect { top: Val::Px(3.0), right: Val::Px(3.0), ..default() },
                        ..default()
                    },
                    BorderColor::all(RED),
                    UiTransform { translation: Val2::percent(-50.0, -50.0), ..default() },
                    Visibility::Hidden,
                ));
            }
        });
    spawn_instruments(&mut commands, f, &mut panels);
    spawn_sight(&mut commands, f, &mut panels);
}

/// The least a suit's corners are apart (px), and how tall a suit is (m), which they grow with as it nears.
const BRACKET: f32 = 34.0;
const TALL: f32 = 20.0;

pub(crate) fn bar(f: f32, n: usize) -> String {
    let k = ((f.clamp(0.0, 1.0) * n as f32).round() as usize).min(n);
    format!("{}{}", "|".repeat(k), "·".repeat(n - k))
}

fn km(d: f32) -> String {
    if d < 1_000.0 { format!("{d:.0} m") } else { format!("{:.1} km", d / 1_000.0) }
}

/// A closing speed with its sign, whole: at rest it's 0, not the "-0" that `{:+.0}` makes of
/// -0.004.
fn signed(v: f32) -> String {
    let v = v.round();
    if v == 0.0 { "0".into() } else { format!("{v:+.0}") }
}

/// Seconds, from ticks.
fn secs(ticks: f32) -> f32 {
    ticks / bc_sim::TICK_HZ as f32
}

/// The frame's special on the H key, and its state, as a row of the arms' table: `asked` is
/// whether MODE is held.
fn special_row(spec: &FrameSpec, o: &OwnState, asked: bool) -> Option<Row> {
    let active = o.flags & own_flags::SPECIAL_ACTIVE != 0;
    let ready = o.weapon_ready & 8 != 0;
    let timer = secs(f32::from(o.special_timer));
    // Charging back, by itself and faster from the fight (`bc_sim::content::specials`).
    let share = f32::from(o.special_charge) / 255.0;
    let cooling = ("CHARGING".to_string(), Tone::Dim);
    let mut gauge = None;
    let (name, (state, tone)) = match spec.special {
        SpecialKind::None => return None,
        SpecialKind::Transform { to, .. } => {
            let name = if to == bc_proto::FrameId::Aquila { "AQUILA" } else { "SUIT MODE" };
            let state = if o.flags & own_flags::TRANSFORMING != 0 {
                (format!("CHANGING {timer:.1} s"), Tone::Amber)
            } else {
                ("READY".into(), Tone::Cyan)
            };
            (name, state)
        }
        SpecialKind::Eclipse { .. } => {
            let state = match (active, asked) {
                (true, _) => ("JAMMING", Tone::Cyan),
                // Held, but broken by firing, or short of energy.
                (false, true) => ("SUPPRESSED", Tone::Amber),
                (false, false) => ("OFF", Tone::Dim),
            };
            ("ECLIPSE", (state.0.into(), state.1))
        }
        SpecialKind::FullSalvo { .. } => {
            let state = if active {
                (format!("FIRING {timer:.1} s"), Tone::Cyan)
            } else if ready {
                ("READY".into(), Tone::Cyan)
            } else {
                gauge = Some(Gauge::new(share, 12, Tone::Dim));
                cooling
            };
            ("FULL SALVO", state)
        }
        SpecialKind::MeleeMove { .. } => {
            let state = if active {
                ("STRIKING".into(), Tone::Cyan)
            } else if ready {
                ("READY".into(), Tone::Cyan)
            } else {
                gauge = Some(Gauge::new(share, 12, Tone::Dim));
                cooling
            };
            ("PINCER STRIKE", state)
        }
        SpecialKind::Ward { deploy, .. } => {
            let state = match (active, asked) {
                (true, _) if o.special_timer < deploy => ("DEPLOYING", Tone::Cyan),
                (true, _) => ("FIELD UP", Tone::Cyan),
                // Held, but short of the energy to send them out.
                (false, true) => ("NO POWER", Tone::Amber),
                (false, false) => ("RACKED", Tone::Dim),
            };
            ("WARDS", (state.0.into(), state.1))
        }
    };
    let value = if gauge.is_some() { format!("{:.0}%", (share * 100.0).floor()) } else { String::new() };
    Some(
        Row { key: "H", label: name.into(), label_tone: Tone::Plain, gauge, value, ..default() }
            .with_state(state, tone),
    )
}

/// What the HUD last explained, and when, so it says each once a while: a shot at a pilot the
/// colony's reach shelters; and which side of the reach's
/// line the pilot was on (`None`: not flying in space under open space), to say when they cross.
#[derive(Default)]
pub struct Said {
    sheltered: f64,
    open: Option<bool>,
    /// Whether they're in a fight, and the hits they'd taken last.
    fight: Fight,
    hits_taken: u32,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_hud(
    game: NonSend<GameClient>,
    controls: Res<Controls>,
    aim: Res<Aim>,
    (chase, goal, mut crosshair): (Res<Chase>, Res<crate::map::ObjectiveState>, ResMut<SightAt>),
    mut texts: Query<(&HudText, &mut Text, &mut TextColor)>,
    mut reticle: Query<
        (&mut Node, &mut Text, &mut TextColor),
        (With<Reticle>, Without<HudText>, Without<LeadMarker>, Without<Bracket>),
    >,
    mut lead: Query<
        (&mut Node, &mut Text, &mut Visibility),
        (With<LeadMarker>, Without<HudText>, Without<Bracket>, Without<Reticle>),
    >,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut markers: Query<
        (
            &mut Node,
            &mut Text,
            &mut TextColor,
            &mut Visibility,
            Has<GrabMarker>,
            Has<BoreMarker>,
            Has<VelocityMarker>,
            Has<LandingMarker>,
            Option<&LandmarkMarker>,
            Option<&HideMarker>,
        ),
        (
            Or<(
                With<GrabMarker>,
                With<DockMarker>,
                With<BoreMarker>,
                With<VelocityMarker>,
                With<LandingMarker>,
                With<LandmarkMarker>,
                With<HideMarker>,
            )>,
            Without<HudText>,
            Without<LeadMarker>,
            Without<Bracket>,
            Without<Reticle>,
        ),
    >,
    mut sales: Local<Sales>,
    mut lurk: Local<Lurk>,
    bodies: Res<DrawnBodies>,
    mut ui: ResMut<crate::page::Ui>,
    settings: Res<crate::settings::SettingsRes>,
    mut readings: ResMut<Readings>,
    mut said: Local<Said>,
) {
    let game = game.borrow();
    let core = &game.core;
    let world = &core.world;
    let now = now_s();
    let t = core.render_tick(now);
    // The lock-on's target, as drawn.
    let locked = game.hard.target(world, t).filter(|_| world.own.is_some_and(|o| o.alive));
    let own = world.own;
    let orrery = world.orrery;
    // Survival rules: the pilot flies what they built, and docks to go home.
    let survival = core.welcome.is_some_and(|w| w.survival);
    // Anime flight rules: the tank is the boost gauge.
    let anime = core.welcome.is_some_and(|w| w.anime);
    let mut set = |which: HudText, s: String, color: Option<Color>| {
        for (h, mut text, mut c) in &mut texts {
            if *h == which {
                text.0.clone_from(&s);
                if let Some(color) = color {
                    c.0 = color;
                }
            }
        }
    };

    // --- Status (top left). ---
    // As flown: the command the prediction flies (the autopilot's too, which flies unassisted when
    // G-strain builds); the server's word while the Orrery has the controls.
    let assisted = match own {
        Some(o) if o.orrery_mode == orrery_mode::SEIZED => o.flags & own_flags::FLIGHT_ASSIST != 0,
        Some(_) if core.inputs.newest != 0 => core.last_cmd.buttons & FLIGHT_ASSIST != 0,
        _ => controls.flight_assist,
    };
    // The grip, likewise armed or not as flown.
    let grip = if core.inputs.newest != 0 { core.last_cmd.buttons & GRIP != 0 } else { controls.grip };
    // Only what isn't as it should be: the autopilot has it, flight assist is off, the link's slow. (The
    // rest is the devtools', `window.__bc`.)
    let mut status = Vec::new();
    if game.autopilot {
        status.push(format!("AUTOPILOT ({})", game.brain.name()));
    }
    if !assisted && own.is_some() {
        status.push("FA OFF".into());
    }
    let ping = core.clock.rtt * 1_000.0;
    if core.clock.synced() && ping > SLOW_PING {
        status.push(format!("PING {ping:.0} ms"));
    }
    set(HudText::Status, status.join("\n"), None);

    // --- Flight, armour, weapons (bottom). ---
    if let Some(o) = own {
        // The suit as drawn: its form, speed and the pilot's body, all at the same moment.
        let view = core.own_view().copied();
        let form = view.map_or(o.frame, |v| v.frame);
        let spec = frame(form);
        let s = &core.predict.state;
        // The suit's stat sheet, from the snapshot as the server builds it: the tank and hold it
        // has, what's broken inside it.
        let tuned = bc_sim::tuning::own_tuning(&o);
        let tank = bc_sim::tuning::tank_cap(spec, &tuned);
        // On a body, the speed is over it.
        // On a body, the speed is over it; locked on, it's relative to the target.
        let (speed, g, strain, limited) = view.map_or((o.vel.length(), 0.0, o.g_strain, false), |v| {
            let speed = match (v.ground, locked) {
                (Some(g), _) => g.rel_vel.length(),
                (None, Some(p)) => (v.flight_vel - p.vel).length(),
                (None, None) => v.flight_vel.length(),
            };
            (speed, v.g, v.g_strain, v.g_limited)
        });
        let feet = footed(core);
        // How the suit stands, for the notes beside the dials.
        let stands = match feet.footing {
            Footing::Grounded if feet.stance < STANCE => "CROUCHED".to_string(),
            Footing::Grounded => "GROUNDED".to_string(),
            Footing::Aloft => {
                let alt = view.and_then(|v| v.ground).map_or(0.0, |g| g.height - STANCE);
                format!("ALOFT\nALT {:.0} m", alt.max(0.0))
            }
            Footing::Free if grip => "GRIP ARMED".to_string(),
            Footing::Free if locked.is_some() => "LOCKED ON".to_string(),
            Footing::Free => String::new(),
        };
        let pct = |f: f32| format!("{:.0}%", f.clamp(0.0, 1.0) * 100.0);
        let mut r = instruments::Readings { parts: o.parts, ..default() };

        // --- Flight: speed and G as dials, the tank, heat, energy, the blows and the strain. ---
        let tolerance = bc_sim::tuning::flight_mods(
            &tuned,
            if anime { bc_sim::tuning::FlightRules::Anime } else { bc_sim::tuning::FlightRules::Real },
            false,
            0,
        )
        .g_tolerance;
        r.flight.title =
            format!("{} {}", bc_sim::content::frame_designation(form), frame_name(form).to_uppercase());
        r.flight.dials = vec![
            Dial {
                gauge: Gauge::speed(speed, spec.fa_speed, spec.fa_speed * bc_sim::flight::FA_BOOST_CRUISE),
                number: format!("{speed:.0}"),
                unit: "M/S".into(),
                unit_tone: Tone::Label,
            },
            Dial {
                gauge: Gauge::g(g, tolerance, limited),
                number: format!("{g:.1}"),
                // Flight assist holding the pilot under their G tolerance.
                unit: if limited { "G LIM".into() } else { "G".into() },
                unit_tone: if limited { Tone::Amber } else { Tone::Label },
            },
        ];
        let full = s.propellant / tank.max(1.0);
        // The ion drive at work: thrust that burns nothing, or the gauge filling faster; a leak;
        // the burst step cooling down (double-tap a direction) or ready.
        let (step, step_tone) = if tuned.leak_kg_s > 0.0 {
            (format!("LEAK -{:.0} kg/s", tuned.leak_kg_s), Tone::Red)
        } else if view.is_some_and(|v| v.ion) {
            ("ION".into(), Tone::Cyan)
        } else if s.burst.cooldown > 0 {
            (format!("STEP {:.1}s", f32::from(s.burst.cooldown) * bc_sim::DT), Tone::Dim)
        } else {
            ("STEP".into(), Tone::Label)
        };
        // The blows' impact on its attitude control (`bc_sim::sim::stagger`), and the stagger once
        // it's past what the suit stands, as flown.
        let impact = f32::from(o.impact) / f32::from(IMPACT_MAX);
        let attitude = if core.predict.stagger > 0 {
            Row::meter("BALANCE", Gauge::new(1.0, 20, Tone::Red), "").with_state("STAGGERED", Tone::Red)
        } else {
            Row::meter("BALANCE", Gauge::load(impact, 20), pct(impact))
        };
        r.flight.rows = vec![
            Row::meter(if anime { "BOOST" } else { "PROP" }, Gauge::store(full, 20), pct(full))
                .with_state(step, step_tone),
            Row::meter("HEAT", Gauge::load(o.heat, 20), pct(o.heat)),
            Row::meter("ENERGY", Gauge::store(o.energy, 20), pct(o.energy)),
            attitude,
            Row::meter("STRAIN", Gauge::load(strain, 20), pct(strain)),
        ];
        r.flight.notes = stands;

        // --- The suit: each part's armour, what's broken inside it, what it's under. ---
        let names = ["HEAD", "TORSO", "L-ARM", "R-ARM", "LEGS", "PACK"];
        let systems = Systems(o.systems);
        let gone = bc_sim::tuning::own_gone(&o);
        let mut faults = Vec::new();
        for (i, n) in names.iter().enumerate() {
            let f = o.parts[i];
            r.suit.rows.push(if f <= 0.0 {
                // Without the head's main camera the cockpit sees through the sub-camera.
                let sub = i == Part::Head as usize && chase.sub_camera();
                Row {
                    value: if sub { "SUB-CAM" } else { "LOST" }.into(),
                    value_tone: if sub { Tone::Amber } else { Tone::Red },
                    ..Row::meter(*n, Gauge::new(0.0, 10, Tone::Red), "")
                }
            } else {
                Row::meter(*n, Gauge::store(f, 10), pct(f))
            });
            // What's broken inside it.
            if f > 0.0 {
                for x in System::of_part(Part::ALL[i]) {
                    match systems.level(x, gone) {
                        DAMAGED => faults.push(format!("{n} {} DMG", x.tag())),
                        FAILED => faults.push(format!("{n} {} OUT", x.tag())),
                        _ => {}
                    }
                }
            }
        }
        // What the suit is under: a scram, a concussion, a repair under way.
        if o.scram > 0 {
            faults.push(format!("SCRAM {:.1}s", f32::from(o.scram) / 30.0));
        }
        if o.concussed > 0 {
            faults.push(format!("CONCUSSED {:.1}s", f32::from(o.concussed) / 30.0));
        }
        if let Some(x) = System::from_index(usize::from(o.repairing)) {
            faults.push(format!("REPAIRING {} {:.0}s", x.tag(), f32::from(o.repair_left) * 8.0 / 30.0));
        }
        // A stim: the lift, then the crash.
        if o.stim > CRASH_TICKS {
            faults.push(format!("STIM +1G {:.0}s", f32::from(o.stim - CRASH_TICKS) / 30.0));
        } else if o.stim > 0 {
            faults.push(format!("CRASHING {:.0}s", f32::from(o.stim) / 30.0));
        }
        // How fed the pilot is (`LIFE.md`): what it does to the G they bear.
        if let Some(note) = bc_client_core::instruments::fed_note(o.fed) {
            faults.push(note);
        }
        r.suit.notes = faults.join("\n");
        let worst = systems.worst(gone);
        r.suit.notes_tone = if o.parts[Part::Torso as usize] < 0.3 || worst == FAILED {
            Tone::Red
        } else if worst == DAMAGED || bc_client_core::instruments::fed_warns(o.fed) {
            Tone::Amber
        } else {
            Tone::Label
        };

        // --- Arms: the weapons as a table, the special, the lock, the Orrery, the rack. ---
        let mut cures = Vec::new();
        let trigger = controls.buttons & (FIRE_PRIMARY | FIRE_SECONDARY) != 0;
        // In space under open space (`bc_sim::colony::reach`): which side of the colony's reach the
        // pilot is on and how far its line is, said again as they cross it; and why a trigger
        // pulled on a pilot it shelters harms nobody.
        let flying = core.own_view().filter(|v| v.alive);
        r.law = flying.and_then(|v| instruments::law_here(world.law, v.pos));
        match flying.filter(|_| world.law == bc_sim::colony::reach::Law::OpenSpace) {
            Some(v) => {
                let open = !bc_sim::colony::reach::in_reach(v.pos);
                if said.open.is_some_and(|was| was != open) {
                    ui.toast(bc_client_core::instruments::reach_crossed(open));
                }
                said.open = Some(open);
                if trigger
                    && now - said.sheltered > 6.0
                    && world.sheltered_under(v.pos, core.last_cmd.aim, t).is_some()
                {
                    said.sheltered = now;
                    ui.toast(bc_client_core::instruments::SHELTERED);
                }
            }
            None => said.open = None,
        }
        // A gun in hand takes the secondary's trigger (`bc_sim::content::salvage::held_gun`).
        let in_hand = world.gun_in_hand();
        for (slot, key) in [(0usize, "LMB"), (1, "RMB"), (2, "F")] {
            if let (1, Some(gun)) = (slot, in_hand) {
                let ready = o.weapon_ready & 0b10 != 0;
                let rounds = weapon(gun).ammo;
                r.arms.rows.push(Row {
                    key,
                    label: format!("{} IN HAND", weapon_name(gun).to_uppercase()),
                    label_tone: Tone::Plain,
                    gauge: (rounds > 0).then(|| Gauge::store(f32::from(o.ammo[1]) / f32::from(rounds), 12)),
                    value: if rounds > 0 { o.ammo[1].to_string() } else { String::new() },
                    state: if ready { "RDY" } else { "---" }.into(),
                    state_tone: if ready { Tone::Cyan } else { Tone::Dim },
                    ..default()
                });
                continue;
            }
            let Some(m) = spec.loadout[slot] else { continue };
            let ready = o.weapon_ready & (1 << slot) != 0;
            let gun = weapon(m.weapon);
            let ammo = o.ammo[slot.min(1)];
            // The heavy beam rifle's charge, or a charged shot's once the tap is past (full: let go).
            let charging = slot == 0
                && match gun.charged {
                    Some(c) => o.charge * f32::from(c.full()) > f32::from(c.tap) + 0.5,
                    None => gun.charge_ticks > 0 && o.charge > 0.0,
                };
            let gauge = if charging {
                let full = gun.charged.is_some() && o.charge > 0.99;
                Some(Gauge::new(o.charge, 12, if full { Tone::Amber } else { Tone::Cyan }))
            } else if gun.ammo > 0 {
                Some(Gauge::store(f32::from(ammo) / f32::from(gun.ammo), 12))
            } else {
                None
            };
            // Not ready: why (the cause on its row, what to do about it in the notes:
            // `bc_client_core::holdup`).
            let why = holdup(spec, &o, slot, core.predict.stagger > 0, world.hand_holding());
            let (state, state_tone) = match why {
                Some(h) => {
                    let words = h.words();
                    let (cause, cure) = instruments::cause_and_cure(&words);
                    if let Some(cure) = cure {
                        cures.push(format!("{key} {cure}"));
                    }
                    let t = match h {
                        Holdup::Lost | Holdup::NotFitted => Tone::Red,
                        Holdup::Cycling(_) | Holdup::Transforming => Tone::Dim,
                        _ => Tone::Amber,
                    };
                    (cause.to_string(), t)
                }
                None if ready => ("RDY".into(), Tone::Cyan),
                None => ("---".into(), Tone::Dim),
            };
            let full = charging && gun.charged.is_some() && o.charge > 0.99;
            r.arms.rows.push(Row {
                key,
                label: weapon_name(m.weapon).to_uppercase(),
                label_tone: Tone::Plain,
                gauge,
                value: if gun.ammo > 0 { ammo.to_string() } else { String::new() },
                state: if full { "FULL".into() } else { state },
                state_tone: if full { Tone::Amber } else { state_tone },
                ..default()
            });
        }
        if let Some(row) = special_row(spec, &o, core.last_cmd.buttons & MODE != 0) {
            r.arms.rows.push(row);
        }
        if let Some(lock) = spec.lock_spec() {
            r.arms.rows.push(if o.lock_target == NO_SLOT {
                Row::meter("LOCK", Gauge::new(0.0, 12, Tone::Cyan), "--")
                    .with_state("aim at a hostile", Tone::Dim)
            } else if o.flags & own_flags::LOCK_ACQUIRED != 0 {
                Row::meter("LOCK", Gauge::new(1.0, 12, Tone::Amber), world.name_of(o.lock_target))
                    .with_state("ACQUIRED", Tone::Amber)
            } else {
                let progress = f32::from(o.lock_progress) / f32::from(lock.lock_ticks);
                Row::meter("LOCK", Gauge::new(progress, 12, Tone::Cyan), world.name_of(o.lock_target))
            });
        }
        if o.flags & own_flags::ORRERY_CAPABLE != 0 {
            let (z, t) = match o.orrery_mode {
                orrery_mode::ACTIVE => ("ACTIVE", Tone::Cyan),
                orrery_mode::SEIZED => ("SEIZED", Tone::Red),
                orrery_mode::LOCKOUT => ("LOCKOUT", Tone::Red),
                _ => ("STANDBY", Tone::Dim),
            };
            r.arms.rows.push(
                Row { key: "Z", ..Row::meter("ORRERY", Gauge::load(o.orrery_strain, 12), "") }
                    .with_state(z, t),
            );
        }
        // The rack (survival): keys 1-4, what's in it.
        let rack = Kits(o.kits);
        let line: Vec<String> = (Kit::ALL.iter().enumerate())
            .filter(|(_, kit)| core.hangar.place.is_some() && rack.get(**kit) > 0)
            .map(|(k, kit)| format!("{} {} {}", k + 1, kit.tag(), rack.get(*kit)))
            .collect();
        if !line.is_empty() {
            cures.push(line.join("  "));
        }
        r.arms.notes = cures.join("   ");
        r.arms.notes_tone = Tone::Label;

        // --- The hold: what's in it, the credits, what's in hand. ---
        let hold = hold_kg(o.frame) + tuned.hold_kg;
        let cargo: u32 = o.cargo_kg.iter().map(|kg| u32::from(*kg)).sum();
        r.hold.rows.push(if hold > 0 {
            let full = cargo as f32 / hold as f32;
            Row::meter(
                "HOLD",
                Gauge::new(full, 12, if full > 0.95 { Tone::Amber } else { Tone::Cyan }),
                format!("{:.1}/{:.1} t", (cargo as f32 / 100.0).ceil() / 10.0, hold as f32 / 1_000.0),
            )
        } else {
            Row {
                label: "HOLD".into(),
                label_tone: Tone::Label,
                value: "NONE".into(),
                value_tone: Tone::Dim,
                ..default()
            }
        });
        let mut credits =
            Row { label: "CR".into(), label_tone: Tone::Label, value_tone: Tone::Amber, ..default() };
        if survival {
            // The hangar's credits; what this sortie has earned in bounties is paid on docking.
            credits.value = core.hangar.credits().to_string();
            credits.value_tone = Tone::Plain;
            if o.credits > 0 {
                credits = credits.with_state(format!("+{} BOUNTY", o.credits), Tone::Green);
            }
        } else {
            credits.value = o.credits.to_string();
            if let Some(before) = sales.credits
                && o.credits > before
            {
                sales.last = Some((o.credits - before, now));
            }
            sales.credits = Some(o.credits);
        }
        if let Some((amount, at)) = sales.last
            && now - at < 5.0
        {
            credits = credits.with_state(format!("SOLD +{amount}"), Tone::Green);
        }
        r.hold.rows.push(credits);
        let mut sv = String::new();
        let base = spec.mass(core.predict.state.propellant);
        let accel = base / (base + o.extra_mass_kg as f32);
        match world.objects.get(usize::from(o.held)).and_then(Option::as_ref).filter(|_| o.held != NO_CHUNK) {
            Some(c) => {
                let fits = !matches!(c.desc.kind, ChunkKind::Hulk { .. })
                    && c.desc.mass_kg <= 2_500
                    && cargo + c.desc.mass_kg <= hold;
                sv.push_str(&format!(
                    "{} {} {}\n{}T throw{}",
                    if fits { "IN HAND" } else { "TOWING" },
                    chunk_name(c.desc.kind),
                    tonnes(c.desc.mass_kg),
                    if fits { "B stow  " } else { "" },
                    if accel < 0.995 { format!("   accel {:.0}%", accel * 100.0) } else { String::new() }
                ));
            }
            None if controls.grab => sv.push_str("G GRAB ON · free hand reaching"),
            None if cargo > 0 => sv.push_str("J jettison"),
            None => {}
        }
        if o.flags & own_flags::DOCKED != 0 {
            let on_hub = o.surface.is_some_and(|s| {
                s.body == bc_proto::BodyRef::Landmark(bc_sim::content::landmarks::DOCKING_HUB)
            });
            if survival {
                let at = if on_hub { "ON THE DECK HATCH" } else { "IN THE DOCK" };
                r.prompt = Some(("ENTER", format!("{at} · INTO YOUR BAY")));
            } else {
                sv.push_str("   DOCKED · colony salvage yard");
            }
        }
        r.hold.notes = sv.trim().replace('\n', "   ");
        r.hold.notes_tone = Tone::Amber;
        // In a fight: a trigger down, a lock either way, a hit taken, a hostile near.
        let warned = own_flags::LOCKED_ON | own_flags::MISSILE_LOCK | own_flags::MISSILE_INCOMING;
        let from = core.own_view().map_or(o.pos, |v| v.pos);
        let near = || {
            world.entities.iter().enumerate().any(|(slot, track)| {
                track.as_ref().is_some_and(|tr| {
                    tr.latest.flags & ent_flags::WRECK == 0
                        && tr.sample(t, &world.bodies).pos.distance(from) < instruments::FIGHT_RANGE
                        && world.foe(slot as u16, from, t)
                })
            })
        };
        let hot = o.alive
            && (controls.buttons & (FIRE_PRIMARY | FIRE_SECONDARY | MELEE) != 0
                || locked.is_some()
                || o.lock_target != NO_SLOT
                || o.flags & warned != 0
                || o.doom > 0
                || world.hits_taken != said.hits_taken
                || near());
        said.hits_taken = world.hits_taken;
        r.fight = said.fight.step(now, hot);
        if !o.alive {
            r.flight.rows.clear();
        }
        r.orrery = orrery.map_or(String::new(), |z| {
            let target = if z.rec_target == NO_SLOT { "-".into() } else { world.name_of(z.rec_target) };
            let level = ["LOW", "MODERATE", "HIGH", "LETHAL"][z.threat_level.min(3) as usize];
            format!(
                "ORRERY{}  {target} {:.0}%  ·  {} {:.0}%  ·  THREAT {level}  ·  FLANKED {:.0}%",
                if z.source_jev { " [Jev]" } else { "" },
                z.rec_target_p * 100.0,
                Maneuver::from_index(z.rec_maneuver as usize).own_label(),
                z.rec_maneuver_p * 100.0,
                z.flanked * 100.0
            )
        });
        readings.0 = r;
    } else {
        readings.0 = default();
    }

    // --- Kill feed. ---
    let mut feed = String::new();
    for line in world.feed.iter().rev().take(6) {
        match *line {
            // With what: the weapon of the blow that breached it (Mecha Royale's kill feed).
            // (Nobody did it: ejected, or flown into something.)
            FeedLine::Kill { killer: NO_SLOT, ref names, .. } => {
                feed.push_str(&format!("{} LOST THEIR SUIT\n", names[1]))
            }
            FeedLine::Kill { weapon, ref names, .. } => feed.push_str(&format!(
                "{} > {}{}\n",
                names[0],
                names[1],
                weapon.map_or(String::new(), |w| format!(" · {}", weapon_name(w)))
            )),
            FeedLine::Seizure { pilot, active, .. } => feed.push_str(&format!(
                "{} {}\n",
                world.name_of(pilot),
                if active { "ORRERY SEIZURE" } else { "released" }
            )),
            FeedLine::Clash { a, b, .. } => {
                feed.push_str(&format!("{} x {} CLASH\n", world.name_of(a), world.name_of(b)))
            }
            FeedLine::Eject { pilot, .. } => feed.push_str(&format!("{} EJECTED\n", world.name_of(pilot))),
            FeedLine::Blast { pilot, .. } => {
                feed.push_str(&format!("{} SELF-DESTRUCTED\n", world.name_of(pilot)))
            }
        }
    }
    set(HudText::Feed, feed.trim_end().to_string(), None);

    // --- Alerts. ---
    let drawn = core.own_view().copied();
    let own_pos = drawn.map_or(Vec3::ZERO, |v| v.pos);
    // Which way something is from the view, for a caution about it.
    let way = |p: Vec3| {
        camera.single().map_or(String::new(), |(_, cam)| {
            let local = cam.rotation().inverse() * (p - own_pos);
            format!(" · {}", instruments::bearing(local))
        })
    };
    // Missiles tracking the pilot, nearest first.
    let mut incoming: Vec<(f32, Vec3)> = world
        .missiles()
        .filter(|m| m.latest.targets_you)
        .map(|m| {
            let p = m.pos_at(t);
            (p.distance(own_pos), p)
        })
        .collect();
    incoming.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Hiding, as the server has it: settling into it, and seen again for firing or being hit.
    let feet = footed(core);
    let cover_now = own.filter(|o| o.alive).map_or(cover::EXPOSED, |o| o.cover);
    if cover_now == cover::SETTLING && lurk.cover != cover::SETTLING {
        lurk.settling = Some(now);
    }
    let fought = core.last_cmd.buttons & (FIRE_PRIMARY | FIRE_SECONDARY | MELEE) != 0
        || world.hits_taken != lurk.hits_taken;
    if fought && matches!(lurk.cover, cover::COLD | cover::HIDDEN) {
        lurk.seen_until = now + SEEN_SECS;
    }
    if cover_now != cover::SETTLING {
        lurk.settling = None;
    }
    lurk.cover = cover_now;
    lurk.hits_taken = world.hits_taken;
    // The grip let go, still armed: on purpose, climbing out of it on the thrusters or changing
    // form, or of its own accord (too fast, the rock gone, blown off).
    if feet.footing == Footing::Free
        && grip
        && let Some((was, body)) = lurk.footing.filter(|f| f.0 != Footing::Free)
    {
        let form = &core.predict.form;
        let can_grip = frame(form.frame).has_legs() && !form.changing();
        // How it let go, from the ticks flown (a slow page sees the hop and the climb out of the
        // grip fall between two of its frames), else as it stood last frame.
        let (p, climbing) = (&core.predict, core.last_cmd.thrust[1] > 0);
        let (was, lifted) = match p.letting_go() {
            Some((before, s)) => (before, lifted_off(&p.bodies(s.tick + 1), body, s.pos, s.vel, climbing)),
            None => {
                let f = &p.mover().flight;
                (was, lifted_off(&p.bodies(p.tick + 1), body, f.pos, f.vel, climbing))
            }
        };
        match let_go(was, lifted, can_grip) {
            LetGo::Flying => ui.toast("FLYING"),
            LetGo::Transformed => {}
            LetGo::Lost => lurk.lost_at = Some(now),
        }
    }
    lurk.footing = Some((feet.footing, feet.body));
    let lurking = own.filter(|o| o.alive).and_then(|_| {
        let left = |since: f64| {
            let settle = f64::from(LURK_SETTLE_TICKS) / f64::from(bc_sim::TICK_HZ);
            (settle - (now - since)).ceil().max(1.0)
        };
        Some(match cover_now {
            _ if now < lurk.seen_until => (format!("SEEN {:.0}", (lurk.seen_until - now).ceil()), AMBER),
            cover::SETTLING => (format!("HIDING {:.0}", lurk.settling.map_or(3.0, left)), AMBER),
            cover::HIDDEN => match feet.spot.or(hide_spot(core)) {
                Some(spot) => (format!("HIDDEN - {spot}"), GREEN),
                None => ("HIDDEN".into(), GREEN),
            },
            cover::COLD => ("COLD".into(), PALE_BLUE),
            _ => return None,
        })
    });
    let own_now = drawn.filter(|v| v.alive).map(|v| v.pos);
    let landing = feet.hint.filter(|_| feet.footing == Footing::Free).map(|h| {
        if !grip {
            ("L - GRIP".to_string(), GREY)
        } else if h.catch {
            (format!("LAND {:.0} m {:.1} m/s", h.height.max(0.0), h.speed), GREEN)
        } else if h.speed > bc_sim::ground::CATCH_SPEED {
            (format!("TOO FAST {:.0} m/s", h.speed), AMBER)
        } else {
            (format!("LAND {:.0} m {:.1} m/s", h.height.max(0.0), h.speed), AMBER)
        }
    });
    let hull = grip && feet.footing == Footing::Free && own_now.is_some_and(|p| off_the_hull(p) < HULL_NEAR);
    let signed_in = core.welcome.is_some_and(|w| w.signed_in);
    // Out of the suit: the pilot ejected from it (`Event::Eject`), or blew it up.
    let (ejected, blown) = if own.is_some_and(|o| !o.alive) { world.my_loss() } else { (false, false) };
    // Who did it and with what, on its own line (the death report, `docs/PEERS.md`).
    let by = world.my_loss_by.as_ref().map_or(String::new(), |(name, w)| loss_line(name, *w));
    let (alert, alert_color) = match own {
        Some(o) if !o.alive && survival && ejected => {
            (format!("EJECTED\n{by}the colony's boat is coming for you, its tugs for your wreck"), AMBER)
        }
        Some(o) if !o.alive && survival && blown => {
            (format!("SELF-DESTRUCTED\n{by}the colony's rescue boat is on its way"), RED)
        }
        Some(o) if !o.alive && survival => {
            (format!("SUIT LOST\n{by}the colony's rescue boat is on its way"), RED)
        }
        Some(o) if !o.alive => {
            let menu: Vec<String> = PLAYABLE_ORDER
                .iter()
                .enumerate()
                .map(|(k, f)| format!("[{}] {}", k + 1, frame_name(*f)))
                .collect();
            let respawn = f32::from(o.respawn_in) * 4.0 / 30.0;
            (
                format!(
                    "{}\n{by}respawn in {respawn:.0} s\n{}\n{}",
                    if ejected {
                        "EJECTED"
                    } else if blown {
                        "SELF-DESTRUCTED"
                    } else {
                        "DESTROYED"
                    },
                    menu[..3].join("  "),
                    menu[3..].join("  ")
                ),
                RED,
            )
        }
        // The torso breached: the reactor is going. Get out, or take someone with you.
        Some(o) if o.alive && o.doom > 0 => (
            format!(
                "DOOMED {:.1} s\nU EJECT · HOLD U SELF-DESTRUCT",
                secs(f32::from(o.doom) * f32::from(DOOM_STEP))
            ),
            RED,
        ),
        // Knocked off balance (`bc_sim::sim::stagger`), as flown: its weapons are down and its
        // thrust is cut until it steadies.
        Some(o) if o.alive && core.predict.stagger > 0 => ("STAGGERED".into(), AMBER),
        Some(o) if o.orrery_mode == orrery_mode::SEIZED => ("ORRERY HAS THE CONTROLS".into(), RED),
        Some(o) if o.alive && drawn.is_some_and(|v| v.blackout) => ("G-LOC  BLACKOUT".into(), RED),
        Some(o) if o.flags & own_flags::MISSILE_INCOMING != 0 => {
            let near = incoming.first().map_or(String::new(), |(d, _)| format!("  {}", km(*d)));
            (format!("MISSILE{near}{}", incoming.first().map_or(String::new(), |(_, p)| way(*p))), RED)
        }
        Some(o) if o.flags & own_flags::MISSILE_LOCK != 0 => ("MISSILE LOCK".into(), RED),
        Some(o) if o.flags & own_flags::LOCKED_ON != 0 => {
            // By whom: the nearest who is.
            let by = (world.entities.iter().flatten())
                .filter(|tr| tr.latest.flags & ent_flags::LOCKED_ON_YOU != 0)
                .map(|tr| tr.sample(t, &world.bodies).pos)
                .min_by(|a, b| a.distance(own_pos).total_cmp(&b.distance(own_pos)));
            (format!("LOCKED ON{}", by.map_or(String::new(), way)), RED)
        }
        // A blow just got through to something inside: say what (for two seconds).
        Some(o)
            if o.alive
                && let Some((_, _, sys, level)) =
                    world.system_hits.iter().rev().find(|(tick, target, ..)| {
                        *target == o.slot && world.tick.saturating_sub(*tick) < 60
                    }) =>
        {
            let name = System::from_index(usize::from(*sys)).map_or("SYSTEM", |x| x.name()).to_uppercase();
            let what = match (*sys, *level) {
                (s, _) if s == System::Reactor as u8 && o.scram > 0 => "SCRAM".to_string(),
                (s, _) if s == System::Cockpit as u8 && o.concussed > 0 => "HIT · CONCUSSED".to_string(),
                (_, FAILED) => "FAILED".to_string(),
                _ => "DAMAGED".to_string(),
            };
            (format!("{name} {what}"), if *level >= FAILED { RED } else { AMBER })
        }
        Some(o) if o.flags & own_flags::TRANSFORMING != 0 => ("TRANSFORMING".into(), CYAN),
        // Something draining the suit with nobody shooting: the cause and the cure, for as long
        // as it lasts (`bc_client_core::holdup::drain`).
        Some(o) if let Some(why) = drain(&o) => (why, AMBER),
        Some(o) if o.alive && lurk.lost_at.is_some_and(|at| now - at < LOST_SECS) => {
            ("GRIP LOST".into(), AMBER)
        }
        Some(_) if lurking.is_some() => lurking.unwrap_or_default(),
        Some(_) if landing.is_some() => landing.unwrap_or_default(),
        Some(_) if hull => ("HULL SPINS - NO GRIP".into(), GREY),
        // At rest on a body, signed in: leave now and the suit stays parked here, hidden; in a
        // hide spot, better hidden.
        Some(o) if o.flags & own_flags::PARKABLE != 0 && signed_in && feet.spot.is_some() => {
            ("HIDE SPOT - log off to leave your suit hidden".into(), GREEN)
        }
        Some(o) if o.flags & own_flags::PARKABLE != 0 && signed_in => {
            ("PARKED - safe to log off here".into(), GREEN)
        }
        _ => (String::new(), RED),
    };
    set(HudText::Alert, alert, Some(alert_color));
    // Where the primary weapon would fire: the aim, held within its mount's reach of the body's
    // axis (as the server fires it). Off the aim while the suit is still turning onto it; none
    // once the part carrying it is shot off.
    let bore = match (own, drawn) {
        (Some(o), Some(v)) if o.alive && v.alive => {
            frame(v.frame).loadout[0].filter(|m| o.parts[m.arm.part() as usize] > 0.0).map(|m| {
                let cone = bc_sim::tuning::cone(m.arm, &bc_sim::tuning::own_tuning(&o));
                bc_sim::math::clamp_to_cone(aim.dir, v.rot * Vec3::Z, cone)
            })
        }
        _ => None,
    }
    .filter(|b| b.angle_between(aim.dir) > 1f32.to_radians());
    // The crosshair's point: what the pilot's eye sees along the aim, where the guns converge
    // (`bc_client_core::aimpoint`). In the cockpit it's the middle of the view; the chase camera
    // sees it from behind and above, so the crosshair is drawn on it there.
    let sight = bc_client_core::aimpoint::eye(core)
        .map(|(eye, _)| (eye, bc_client_core::aimpoint::range(core, eye, aim.dir, t)));
    let Ok((cam, cam_tf)) = camera.single() else { return };
    if let Ok((mut node, mut r, mut color)) = reticle.single_mut() {
        color.0 = if bore.is_some() { Color::srgba(0.55, 0.92, 1.0, 0.35) } else { CYAN };
        // On the point, wherever the camera is (looking round from the seat, it may be out of
        // view: then it isn't drawn).
        let at = sight.map(|(eye, range)| cam.world_to_viewport(cam_tf, eye + aim.dir * range).ok());
        r.0 = if matches!(at, Some(None)) { String::new() } else { "+".into() };
        let at = at.flatten();
        let (left, top) =
            at.map_or((Val::Percent(50.0), Val::Percent(50.0)), |p| (Val::Px(p.x), Val::Px(p.y)));
        if node.left != left || node.top != top {
            node.left = left;
            node.top = top;
        }
        crosshair.set_if_neq(SightAt { left, top, on: !r.0.is_empty() });
    }

    // --- Screen-space markers. ---
    if let Ok((mut node, mut text, mut vis)) = lead.single_mut() {
        // The Orrery's firing solution, which weighs the target's maneuvers; else, locked on, where a
        // shot from the primary meets the target if it flies on as it is (the ◆, and how long
        // the shot takes).
        // A full charge leads for the charged shot.
        let primary = own.and_then(|o| {
            let w = weapon(frame(o.frame).loadout[0]?.weapon);
            Some(match w.charged {
                Some(c) if o.charge > 0.99 => weapon(c.shot),
                _ => w,
            })
        });
        let mark = match (orrery, own, locked, drawn) {
            (Some(z), Some(o), _, _) if z.has_solution && o.alive => {
                Some((own_pos + z.solution * 1_500.0, format!("[ ]{:.0}%", z.hit_p * 100.0), 16.0))
            }
            // Where the target will be when the shot gets there: the crosshair on it, the guns
            // converge on it (they make up the suit's own drift themselves).
            (_, Some(o), Some(p), Some(_)) if o.alive && settings.0.lead => primary
                .filter(|w| matches!(w.class, WeaponClass::Beam | WeaponClass::Ballistic))
                .and_then(|w| intercept(own_pos, Vec3::ZERO, w.speed, p.pos, p.vel, Vec3::ZERO))
                .map(|sol| (p.pos + p.vel * sol.t, format!("◆ {:.2}s", sol.t), 6.0)),
            _ => None,
        };
        match mark.map(|(point, s, dx)| (cam.world_to_viewport(cam_tf, point), s, dx)) {
            Some((Ok(p), s, dx)) => {
                node.left = Val::Px(p.x - dx);
                node.top = Val::Px(p.y - 10.0);
                text.0 = s;
                *vis = Visibility::Inherited;
            }
            _ => *vis = Visibility::Hidden,
        }
    }
    // The chunk nearest the free hand: green when it can be grabbed.
    let mut grab_at: Option<(Vec3, String, Color)> = None;
    let mut dock_at: Option<(Vec3, String)> = None;
    if let (Some(o), Some(view)) = (own.filter(|o| o.alive), drawn) {
        let rot = view.rot;
        let right = o.parts[Part::ArmL as usize] <= 0.0;
        let hand = own_pos + rot * if right { ArmSlot::Right } else { ArmSlot::Left }.muzzle();
        let vel = view.flight_vel;
        let held_by = Some((view.pos, view.rot));
        let mut best: Option<(f32, u16)> = None;
        if o.held == NO_CHUNK {
            for (id, c) in world.objects.iter().enumerate() {
                let Some(c) = c else { continue };
                if !matches!(c.motion, ObjectMotion::Free(_)) {
                    continue;
                }
                let Some((p, _)) = world.object_pose(id as u16, t, held_by) else { continue };
                let gap = p.distance(hand) - chunks::radius(&c.desc);
                if gap < 150.0 && best.is_none_or(|(g, _)| gap < g) {
                    best = Some((gap, id as u16));
                }
            }
        }
        if let Some((gap, id)) = best
            && let (Some(c), Some((p, _))) =
                (world.objects[usize::from(id)].as_ref(), world.object_pose(id, t, held_by))
        {
            let ObjectMotion::Free(seg) = c.motion else { unreachable!() };
            let catchable = gap <= REACH && (seg.vel - vel).length() <= CATCH_SPEED;
            let color = if catchable { GREEN } else { AMBER };
            grab_at = Some((
                p,
                format!(
                    "[{}] {} {}  {:.0} m",
                    if catchable { "G" } else { " " },
                    chunk_name(c.desc.kind),
                    tonnes(c.desc.mass_kg),
                    gap.max(0.0)
                ),
                color,
            ));
        }
        let cargo_value: u32 = o.cargo_kg.iter().enumerate().map(|(k, kg)| u32::from(*kg) * PRICE[k]).sum();
        let held_value = world
            .objects
            .get(usize::from(o.held))
            .and_then(Option::as_ref)
            .filter(|_| o.held != NO_CHUNK)
            .map_or(0, |c| c.desc.mass_kg * PRICE[material(c.desc.kind)]);
        if survival {
            // Home is always marked: at rest inside the dock's ring of lights, Enter. Coming in, it
            // says to come to rest: there, as docked, Enter docks (anywhere else it's the radio's,
            // `bc_client_core::dock`).
            let d = km(DOCK_CENTER.distance(own_pos));
            let text = if o.flags & own_flags::DOCKED != 0 {
                format!("DOCK {d}  ENTER: home")
            } else if bc_client_core::dock::near(own_pos) {
                format!("DOCK {d}  AT REST IN ITS RING: ENTER")
            } else {
                format!("DOCK {d}")
            };
            dock_at = Some((DOCK_CENTER, text));
        } else if cargo_value + held_value > 0 {
            dock_at = Some((
                DOCK_CENTER,
                format!("DOCK {}  ~{} cr", km(DOCK_CENTER.distance(own_pos)), cargo_value + held_value),
            ));
        }
    }
    // (The objective's ◆ says it.)
    dock_at = dock_at.filter(|(p, _)| goal.marked.is_none_or(|m| m.distance(*p) > SAME_SPOT));
    // Which way the suit drifts: ahead of the camera, or behind it (then the way it comes from).
    // On a body, over it; flying, relative to a landmark near enough to matter.
    let landmarks: Vec<(u8, bc_sim::bodies::BodyPose, f32, Vec3)> = bodies
        .set
        .landmarks()
        .iter()
        .enumerate()
        .filter_map(|(k, d)| {
            let pose = bodies.pose(Body::Landmark(k as u8))?;
            let at = own_now?;
            let pr = d.shape.probe(pose.to_local(at));
            Some((k as u8, pose, pr.dist, pose.rot * pr.normal))
        })
        .collect();
    let drift = drawn.map(|v| match (v.ground, locked) {
        (Some(g), _) => g.rel_vel,
        // Locked on: how the suit moves about its target.
        (None, Some(p)) => v.flight_vel - p.vel,
        (None, None) => landmarks
            .iter()
            .filter(|l| l.2 < RELATIVE_NEAR)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map_or(v.flight_vel, |l| v.flight_vel - l.1.point_vel(v.pos)),
    });
    let velocity = match (own, drawn, drift) {
        (Some(o), Some(v), Some(drift)) if o.alive && v.alive && drift.length() > DRIFT => {
            let dir = drift.normalize();
            let ahead = dir.dot(cam_tf.forward().as_vec3()) >= 0.0;
            Some(if ahead { (dir, "-o-") } else { (-dir, "-x-") })
        }
        _ => None,
    };
    // The landing ring, on the surface the armed grip would land the suit on.
    let ring = feet
        .hint
        .filter(|_| grip && feet.footing == Footing::Free && own_now.is_some())
        .map(|h| (h.point, "( _ )".to_string(), if h.catch { GREEN } else { AMBER }));
    let clear = cam.logical_viewport_rect().map(|r| clear_view(r, chase.in_cockpit()));
    for (mut node, mut text, mut color, mut vis, grab, is_bore, is_velocity, is_ring, landmark, hide) in
        &mut markers
    {
        let centred = is_bore || is_velocity || is_ring;
        let what = if is_bore {
            let (from, range) = sight.unwrap_or((own_pos, 1_500.0));
            bore.map(|b| (from + b * range, "( )".to_string(), CYAN))
        } else if is_velocity {
            velocity.map(|(d, s)| (cam_tf.translation() + d * 1_500.0, s.to_string(), PALE_GREEN))
        } else if is_ring {
            ring.clone()
        } else if let Some(&LandmarkMarker(k)) = landmark {
            // Named while it's near, but not while standing on it; of two about one middle (the hub and
            // its spokes), the nearer.
            let hid = |l: &(u8, bc_sim::bodies::BodyPose, f32, Vec3)| {
                landmarks
                    .iter()
                    .any(|o| o.0 != l.0 && o.1.pos.distance(l.1.pos) < SAME_SPOT && (o.2, o.0) < (l.2, l.0))
            };
            landmarks
                .iter()
                .find(|l| l.0 == k && l.2 < LANDMARK_NEAR && feet.body != Body::Landmark(k) && !hid(l))
                .zip(drawn)
                .map(|(l, v)| {
                    let rate = range_rate(v.flight_vel - l.1.point_vel(v.pos), l.3);
                    let name = LANDMARKS[usize::from(k)].name;
                    (l.1.pos, format!("{name}  {}  {} m/s", km(l.2.max(0.0)), signed(rate)), CYAN)
                })
        } else if let Some(&HideMarker(k, i)) = hide {
            // Not the one it stands in.
            landmarks.iter().find(|l| l.0 == k && l.2 < LANDMARK_NEAR).and_then(|l| {
                let spot = LANDMARKS[usize::from(k)].hides.get(usize::from(i))?;
                if feet.body == Body::Landmark(k) && feet.spot == Some(spot.name) {
                    return None;
                }
                let at = l.1.to_world(spot.center);
                Some((at, format!("<> {} {}", spot.name, km(at.distance(own_pos))), AMBER))
            })
        } else if grab {
            grab_at.clone()
        } else {
            dock_at.clone().map(|(p, s)| (p, s, AMBER))
        };
        match what.map(|(p, s, c)| (cam.world_to_viewport(cam_tf, p), s, c)) {
            // (Behind the dash, from the seat, it isn't in view.)
            Some((Ok(p), s, c)) if clear.is_none_or(|r| r.contains(p)) => {
                // Symbols are centred on their point (their `UiTransform`); labels start just left
                // of theirs.
                let (dx, dy) = if centred { (0.0, 0.0) } else { (-20.0, -8.0) };
                node.left = Val::Px(p.x + dx);
                node.top = Val::Px(p.y + dy);
                text.0 = s;
                color.0 = c;
                *vis = Visibility::Inherited;
            }
            _ => *vis = Visibility::Hidden,
        }
    }
}

/// After everything that places the labels over the world: one that would cover what's written
/// over the view (what's round the sight, the objective's panel, the status lines and the kill feed) or,
/// from the seat, the cockpit's dash and its rail, moves the shortest way clear of it, staying on the
/// screen. Labels passing behind them were text over text.
#[allow(clippy::type_complexity)]
pub fn keep_clear_of_panels(
    chase: Res<Chase>,
    panels: Query<
        (&ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&HudText>),
        Or<(With<Covers>, With<crate::map::ObjectivePanel>, With<HudText>)>,
    >,
    mut labels: Query<
        (&mut Node, &ComputedNode, Option<&UiTransform>),
        (With<ClearOfPanels>, Without<Covers>),
    >,
    camera: Query<&Camera, With<MainCamera>>,
) {
    let Some(view) = camera.single().ok().and_then(Camera::logical_viewport_size) else { return };
    let mut boxes: Vec<Rect> = panels
        .iter()
        // (The caution comes up in its own plate.)
        .filter(|(n, _, shown, text)| {
            text.is_none_or(|t| *t != HudText::Alert) && shown.get() && n.size() != Vec2::ZERO
        })
        .map(|(n, at, ..)| {
            let s = n.inverse_scale_factor();
            Rect::from_center_size(at.translation * s, n.size() * s)
        })
        .collect();
    if chase.in_cockpit() {
        let clear = clear_view(Rect::from_corners(Vec2::ZERO, view), true);
        boxes.push(Rect::new(0.0, clear.max.y, view.x, view.y * 1.2));
        boxes.push(Rect::new(0.0, -view.y * 0.2, view.x, clear.min.y));
    }
    const GAP: f32 = 4.0;
    for (mut node, computed, shift) in &mut labels {
        let (Val::Px(left), Val::Px(top)) = (node.left, node.top) else { continue };
        let size = computed.size() * computed.inverse_scale_factor();
        // Where it's drawn: its corner, moved by its own transform (a share of its size, or px).
        let moved = |v: Val, s: f32| match v {
            Val::Percent(p) => s * p / 100.0,
            Val::Px(px) => px,
            _ => 0.0,
        };
        let off = shift.map_or(Vec2::ZERO, |t| {
            Vec2::new(moved(t.translation.x, size.x), moved(t.translation.y, size.y))
        });
        let start = Vec2::new(left, top) + off;
        let mut at = start;
        // Out of one can be into another: a few goes.
        for _ in 0..4 {
            let r = Rect::from_corners(at, at + size);
            let Some(b) = boxes.iter().find(|b| !r.intersect(**b).is_empty()) else { break };
            let ways = [
                Vec2::new(at.x, b.min.y - GAP - size.y),
                Vec2::new(at.x, b.max.y + GAP),
                Vec2::new(b.min.x - GAP - size.x, at.y),
                Vec2::new(b.max.x + GAP, at.y),
            ];
            let on_screen =
                |p: &Vec2| p.x >= 0.0 && p.y >= 0.0 && p.x + size.x <= view.x && p.y + size.y <= view.y;
            let Some(to) = ways
                .into_iter()
                .filter(on_screen)
                .min_by(|a, c| (*a - at).length_squared().total_cmp(&(*c - at).length_squared()))
            else {
                break;
            };
            at = to;
        }
        if at != start {
            node.left = Val::Px(left + at.x - start.x);
            node.top = Val::Px(top + at.y - start.y);
        }
    }
}

/// The view the world's marks have, of `view`: from the seat, between the cockpit's rail and its dash.
pub fn clear_view(view: Rect, seat: bool) -> Rect {
    if !seat {
        return view;
    }
    let h = view.height();
    Rect::new(view.min.x, view.min.y + h * RAIL_FOOT, view.max.x, view.min.y + h * DASH_TOP)
}

/// The pitch ladder in the cockpit wherever there's a down (on a body: its ground's): the horizon across the view and a rung every 10°, rolled as the view is,
/// so a pilot flying from the seat always knows which way is down.
pub fn update_horizon(
    game: NonSend<GameClient>,
    chase: Res<Chase>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut rungs: Query<(&Rung, &mut Node, &mut UiTransform, &mut Visibility)>,
) {
    let game = game.borrow();
    let core = &game.core;
    let view = core.own_view().filter(|v| v.alive && chase.cockpit());
    let up = view.and_then(|v| v.ground).map(|g| g.up);
    let shown = camera.single().ok().zip(up).zip(view);
    for (rung, mut node, mut tf, mut vis) in &mut rungs {
        let Some((((cam, cam_tf), up), _)) = shown else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let eye = cam_tf.translation();
        let fwd = cam_tf.forward().as_vec3();
        // The view's heading laid flat, then tilted up by the rung's pitch.
        let flat = (fwd - up * fwd.dot(up)).normalize_or(Vec3::ZERO);
        if flat == Vec3::ZERO {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let a = f32::from(rung.0).to_radians();
        let dir = flat * a.cos() + up * a.sin();
        let at = cam.world_to_viewport(cam_tf, eye + dir * 1_000.0).ok();
        // The roll: the horizon's run across the screen.
        let right = flat.cross(up);
        let ends = cam
            .world_to_viewport(cam_tf, eye + (dir + right * 0.05) * 1_000.0)
            .ok()
            .zip(cam.world_to_viewport(cam_tf, eye + (dir - right * 0.05) * 1_000.0).ok());
        match (at, ends) {
            (Some(p), Some((a, b))) => {
                node.left = Val::Px(p.x);
                node.top = Val::Px(p.y);
                let d = a - b;
                tf.rotation = Rot2::radians(d.y.atan2(d.x));
                vis.set_if_neq(Visibility::Inherited);
            }
            _ => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Flashes the hit marker round the reticle as a shot of the pilot's lands on a suit, growing a little as it fades.
pub fn update_hit_marker(
    time: Res<crate::view::VisTime>,
    strikes: Res<crate::view::Strikes>,
    mut marker: Query<(&mut Visibility, &mut UiTransform), With<HitMarker>>,
) {
    let Ok((mut vis, mut tf)) = marker.single_mut() else { return };
    let since = time.now - strikes.marker_at;
    let on = (0.0..HIT_MARKER_S).contains(&since);
    vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if on {
        tf.scale = Vec2::splat(1.0 + 0.6 * (since / HIT_MARKER_S) as f32);
    }
}

/// Sizes the [`SpreadRing`] to the widest cone of the suit's guns (`bc_sim::tuning::scatter`), as
/// the camera draws it round the aim; hidden without a gun that spreads, or one so tight the
/// crosshair covers it.
pub fn update_spread_ring(
    game: NonSend<GameClient>,
    aim: Res<Aim>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut ring: Query<(&mut Node, &mut Visibility), With<SpreadRing>>,
) {
    let Ok((mut node, mut vis)) = ring.single_mut() else { return };
    let game = game.borrow();
    let spread = game.core.world.own.filter(|o| o.alive).map_or(0.0, |o| {
        frame(o.frame).loadout[..2]
            .iter()
            .flatten()
            .map(|m| weapon(m.weapon))
            .filter(|w| matches!(w.class, WeaponClass::Beam | WeaponClass::Ballistic))
            .map(|w| w.spread)
            .fold(0.0, f32::max)
    });
    let radius = camera.single().ok().filter(|_| spread > 0.0).and_then(|(cam, tf)| {
        let eye = tf.translation();
        let side = aim.dir.any_orthonormal_vector();
        let edge = aim.dir * spread.cos() + side * spread.sin();
        let c = cam.world_to_viewport(tf, eye + aim.dir * 1_000.0).ok()?;
        let e = cam.world_to_viewport(tf, eye + edge * 1_000.0).ok()?;
        Some((c, c.distance(e)))
    });
    match radius {
        Some((c, r)) if r >= 3.0 => {
            node.left = Val::Px(c.x - r);
            node.top = Val::Px(c.y - r);
            node.width = Val::Px(2.0 * r);
            node.height = Val::Px(2.0 * r);
            *vis = Visibility::Inherited;
        }
        _ => *vis = Visibility::Hidden,
    }
}

/// The HUD is the suit's: hidden on the title, while the link is down, and while the launch shot holds
/// (`launch_shot`): it comes up as the pilot gets the controls.
#[allow(clippy::type_complexity)]
pub fn show_hud(
    ui: Res<crate::page::Ui>,
    indoors: Res<crate::hangar::Indoors>,
    map: Res<crate::map::MapOpen>,
    shot: Res<crate::launch_shot::LaunchShot>,
    mut dev: ResMut<crate::dev_hooks::DevStatus>,
    mut root: Query<&mut Visibility, Or<(With<HudRoot>, With<Instruments>, With<Sight>)>>,
) {
    // On foot in the bay the page draws what the pilot needs; the map, when it's open, takes the
    // screen (it marks the suits in sight itself).
    let on = ui.playing() && !indoors.0 && !map.0 && !shot.holds(now_s());
    dev.set("hud_shown", on);
    let want = if on { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut root {
        v.set_if_neq(want);
    }
}

/// What a target bracket shows: where, its tag, its colour.
struct Mark {
    at: Vec2,
    tag: String,
    color: Color,
    /// How far apart its corners are, px.
    size: f32,
}

/// Target brackets on the nearest suits and on missiles tracking the pilot, and chevrons at the
/// edge of the view on what's off it that matters: a missile tracking them, whoever is locking on
/// to them, a hostile within [`NEAR`].
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_marks(
    game: NonSend<GameClient>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut brackets: Query<(&Bracket, &mut Node, &mut Visibility), Without<EdgeMarker>>,
    mut corners: Query<(&BracketCorner, &mut BorderColor), Without<EdgeMarker>>,
    mut tags: Query<
        (&BracketTag, &mut Text, &mut TextColor, &mut Node),
        (Without<Bracket>, Without<EdgeMarker>),
    >,
    mut edges: Query<
        (&EdgeMarker, &mut Node, &mut UiTransform, &mut BorderColor, &mut Visibility),
        (Without<Bracket>, Without<BracketCorner>),
    >,
    chase: Res<Chase>,
    mut readings: ResMut<Readings>,
    mut focus: ResMut<FocusAt>,
) {
    const NEAR: f32 = 2_000.0;
    focus.0 = None;
    let game = game.borrow();
    let core = &game.core;
    let world = &core.world;
    let t = core.render_tick(now_s());
    let own = world.own;
    let orrery = world.orrery;
    let own_pos = core.own_view().map_or(Vec3::ZERO, |v| v.pos);
    let Ok((cam, cam_tf)) = camera.single() else { return };
    let Some(rect) = cam.logical_viewport_rect().map(|r| clear_view(r, chase.in_cockpit())) else { return };
    // How large a metre is a metre away, px.
    let metre = cam.logical_viewport_size().map_or(0.0, |v| v.y * 0.5) * cam.clip_from_view().y_axis.y;
    // On the screen (in front and within the view), or off it.
    let project = |p: Vec3| cam.world_to_viewport(cam_tf, p).ok().filter(|v| rect.contains(*v));
    let mut marks: [Option<Mark>; BRACKETS + MISSILE_MARKERS] = std::array::from_fn(|_| None);
    let mut off: Vec<(Vec3, Color)> = Vec::new();
    let mut incoming: Vec<(f32, Vec3)> = world
        .missiles()
        .filter(|m| m.latest.targets_you)
        .map(|m| {
            let p = m.pos_at(t);
            (p.distance(own_pos), p)
        })
        .collect();
    incoming.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (k, &(d, p)) in incoming.iter().enumerate() {
        match project(p) {
            Some(at) if k < MISSILE_MARKERS => {
                marks[BRACKETS + k] = Some(Mark { at, tag: format!("MSL {}", km(d)), color: RED, size: 20.0 })
            }
            Some(_) => {}
            None => off.push((p, RED)),
        }
    }
    let mut shown: Vec<(f32, u16)> = world
        .entities
        .iter()
        .enumerate()
        .filter_map(|(slot, tr)| {
            tr.as_ref().map(|tr| (tr.sample(t, &world.bodies).pos.distance(own_pos), slot as u16))
        })
        .collect();
    shown.sort_by(|a, b| a.0.total_cmp(&b.0));
    let lock = own.filter(|o| o.alive && o.lock_target != NO_SLOT);
    let hard = game.hard.slot();
    let own_vel = core.own_view().map_or(Vec3::ZERO, |v| v.flight_vel);
    // The brackets on screen, each with its full tag, its range tag and its colour, for
    // `bc_client_core::tags` to choose what each says.
    let mut seen: Vec<Seen> = Vec::with_capacity(BRACKETS);
    let mut said: Vec<(usize, Vec2, String, String, Color, f32, Target)> = Vec::with_capacity(BRACKETS);
    for (k, &(dist, slot)) in shown.iter().enumerate() {
        let Some(track) = world.entity(slot) else { continue };
        let e = &track.latest;
        let pos = track.sample(t, &world.bodies).pos;
        // Fair game by the sector's law (`World::foe`): another side's, or a pilot of the pilot's own
        // out in open space with them, which shows amber and says so.
        let hostile = world.foe(slot, own_pos, t);
        let open_foe = hostile && e.faction == world.faction;
        let wreck = e.flags & ent_flags::WRECK != 0;
        let locked_on_you = e.flags & ent_flags::LOCKED_ON_YOU != 0;
        // The pilot's own lock-on: where it is always shows, on screen or off it.
        let locked_on = hard == Some(slot);
        let Some(at) = project(pos) else {
            if locked_on {
                off.push((pos, CYAN));
            } else if !wreck && (locked_on_you || (hostile && dist < NEAR)) {
                off.push((pos, if locked_on_you { RED } else { AMBER }));
            }
            continue;
        };
        if k >= BRACKETS {
            continue;
        }
        // Its pilot is offline, asleep in the cockpit.
        let asleep = e.flags & ent_flags::ASLEEP != 0 && !wreck;
        let orrery_target = orrery.is_some_and(|z| z.rec_target == slot);
        let warn = if locked_on_you { "  LOCK!" } else { "" };
        // The pilot's own missile lock on it: building, or acquired.
        let locking = lock.filter(|o| o.lock_target == slot).map(|o| match frame(o.frame).lock_spec() {
            _ if o.flags & own_flags::LOCK_ACQUIRED != 0 => "\nLOCKED".to_string(),
            Some(l) => format!("\n{}", bar(f32::from(o.lock_progress) / f32::from(l.lock_ticks), 6)),
            None => String::new(),
        });
        // Its attitude control: the designation's impact building toward a stagger (Armored
        // Core's gauge, from the own state), and anyone staggered (from its event).
        let impact = lock
            .filter(|o| o.lock_target == slot && !wreck)
            .and_then(|o| match o.target_impact {
                TARGET_STAGGERED => Some("\nSTAGGERED".to_string()),
                0 => None,
                n => Some(format!("\nBALANCE {}", bar(f32::from(n) / f32::from(IMPACT_MAX), 6))),
            })
            .or_else(|| (!wreck && world.is_staggered(slot, t)).then(|| "\nSTAGGERED".to_string()));
        // Locked on: how fast it closes (+) or opens.
        let closing = locked_on.then(|| {
            let to = (pos - own_pos).normalize_or_zero();
            format!("\nLOCK-ON {} m/s", signed(-(track.sample(t, &world.bodies).vel - own_vel).dot(to)))
        });
        let full = format!(
            "{}{}{}{}\n{}{}{}{}{}{}",
            world.name_of(slot),
            pilot_tag(e.pilot),
            if open_foe && !wreck { " OPEN" } else { "" },
            warn,
            km(dist),
            if e.pilot == PilotKind::Agent { " agent" } else { "" },
            if asleep { " ASLEEP" } else { "" },
            locking.as_deref().unwrap_or(""),
            closing.as_deref().unwrap_or(""),
            impact.as_deref().unwrap_or("")
        );
        // What the Orrery thinks it does next.
        let next = orrery.and_then(|z| {
            let th = z.threats[..z.threat_count as usize].iter().find(|th| th.slot == slot)?;
            let best = (0..7).max_by(|a, b| th.probs[*a].total_cmp(&th.probs[*b]))?;
            Some(format!("NEXT {} {:.0}%", Maneuver::from_index(best).label(), th.probs[best] * 100.0))
        });
        let doing = [
            warn,
            locking.as_deref().unwrap_or(""),
            closing.as_deref().unwrap_or(""),
            impact.as_deref().unwrap_or(""),
            next.as_deref().unwrap_or(""),
        ];
        let target = Target {
            name: format!(
                "{}{}{}{}",
                world.name_of(slot),
                pilot_tag(e.pilot),
                if open_foe && !wreck { " OPEN" } else { "" },
                if asleep { " ASLEEP" } else { "" }
            ),
            armour: f32::from(track.state_at(t).parts[Part::Torso as usize]) / 7.0,
            range: km(dist),
            said: doing.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  "),
        };
        let size = (TALL * metre / dist.max(1.0)).clamp(BRACKET, rect.height() * 0.6);
        let range = if locked_on_you { format!("LOCK {}", km(dist)) } else { km(dist) };
        let color = if wreck {
            Color::srgb(0.5, 0.5, 0.5)
        } else if locked_on {
            CYAN
        } else if locking.is_some() {
            AMBER
        } else if orrery_target {
            ORRERY_PINK
        } else if asleep {
            Color::srgb(0.55, 0.66, 0.8)
        } else if open_foe {
            AMBER
        } else if hostile {
            RED
        } else {
            GREEN
        };
        seen.push(Seen {
            at: at.to_array(),
            dist,
            hostile,
            wreck,
            locked_on,
            locking: locking.is_some() || impact.is_some(),
            orrery: orrery_target,
            locked_on_you,
            half: size * 0.5,
        });
        said.push((k, at, full, range, color, size, target));
    }
    // One focus named in full and bright, anyone close named, a few ranges, no tag on another;
    // the other brackets dimmed (`docs/UI.md`: quiet until it matters).
    let mut chosen = [Shown::default(); BRACKETS];
    tags::choose(&seen, &mut chosen);
    for ((k, at, full, range, color, size, target), shown) in said.into_iter().zip(chosen) {
        // The focus has a plate of its own, on its corners (`sight`), and the dash its armour.
        if shown.focus {
            focus.0 = Some((Vec2::new(at.x, (at.y - size * 0.5 - 8.0).max(rect.min.y + 24.0)), color, at));
            readings.target = Some(target);
        }
        let tag = match shown.tag {
            _ if shown.focus => String::new(),
            Tag::Full => full,
            Tag::Range => range,
            Tag::Bare => String::new(),
        };
        let color = if shown.focus { color } else { color.with_alpha(0.6) };
        marks[k] = Some(Mark { at, tag, color, size });
    }
    for (b, mut node, mut vis) in &mut brackets {
        match &marks[b.0] {
            Some(m) => {
                node.left = Val::Px(m.at.x);
                node.top = Val::Px(m.at.y);
                (node.width, node.height) = (Val::Px(m.size), Val::Px(m.size));
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
    for (c, mut border) in &mut corners {
        if let Some(m) = &marks[c.0] {
            *border = BorderColor::all(m.color);
        }
    }
    for (tag, mut text, mut color, mut node) in &mut tags {
        if let Some(m) = &marks[tag.0] {
            node.left = Val::Px(m.size + 5.0);
            node.display = if m.tag.is_empty() { Display::None } else { Display::Flex };
            if text.0 != m.tag {
                text.0.clone_from(&m.tag);
            }
            color.0 = m.color;
        }
    }
    // The chevrons: from the middle of the view toward each, where that meets the view's edge.
    let centre = rect.center();
    let half = (rect.half_size() - Vec2::splat(26.0)).max(Vec2::splat(1.0));
    let to_cam = cam_tf.affine().inverse();
    for (m, mut node, mut ui, mut border, mut vis) in &mut edges {
        let Some(&(p, color)) = off.get(m.0) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let local = to_cam.transform_point3(p);
        // Screen space: x right, y down. Straight behind reads as below.
        let d = Vec2::new(local.x, -local.y).try_normalize().unwrap_or(Vec2::Y);
        let reach = (half.x / d.x.abs().max(1e-4)).min(half.y / d.y.abs().max(1e-4));
        let at = centre + d * reach;
        node.left = Val::Px(at.x);
        node.top = Val::Px(at.y);
        ui.rotation = Rot2::radians(d.y.atan2(d.x) + std::f32::consts::FRAC_PI_4);
        *border = BorderColor::all(color);
        vis.set_if_neq(Visibility::Inherited);
    }
}

/// The caution banner: hazard stripes for a warning, a plain plate for a notice, hidden without one.
pub fn update_caution(
    looks: Res<HudLooks>,
    alert: Query<(&HudText, &Text, &TextColor)>,
    mut caution: Query<(&mut MaterialNode<PanelMaterial>, &mut Visibility), With<Caution>>,
    chase: Res<Chase>,
    mut at: Query<&mut Node, With<CautionAt>>,
) {
    // Between the sight and the dash, standing on it, clear of what's written by the arcs' feet; from
    // outside, between the sight and the weapons.
    let (top, bottom) = if chase.in_cockpit() {
        (Val::Auto, Val::Percent((1.0 - DASH_TOP) * 100.0 + 1.5))
    } else {
        (Val::Percent(75.5), Val::Auto)
    };
    for mut n in &mut at {
        if (n.top, n.bottom) != (top, bottom) {
            (n.top, n.bottom) = (top, bottom);
        }
    }
    let (text, color) = alert
        .iter()
        .find(|(h, ..)| **h == HudText::Alert)
        .map_or((true, RED), |(_, t, c)| (t.0.is_empty(), c.0));
    for (mut look, mut vis) in &mut caution {
        vis.set_if_neq(if text { Visibility::Hidden } else { Visibility::Inherited });
        let want = if color == RED { &looks.caution } else { &looks.notice };
        if look.0 != *want {
            look.0 = want.clone();
        }
    }
}

/// The death report's line: who brought the suit down, and with what (the breaching blow's weapon),
/// ending in a newline so it sits between the verdict and what comes next.
fn loss_line(name: &str, weapon: Option<bc_proto::WeaponKind>) -> String {
    match weapon {
        Some(w) => format!("BY {name} · {}\n", weapon_name(w).to_uppercase()),
        None => format!("BY {name}\n"),
    }
}
