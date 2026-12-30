//! Where to go and what to do: the current objective on the HUD with its waypoint in the world
//! (◆, held at the edge of the view while it's off it), and M, which opens the chart (`chart.rs`)
//! with every objective beside it.
//!
//! The objectives themselves (what they are, when each is done, where its waypoint is) are
//! `bc_client_core::objectives`; this draws them, and keeps what's done in the settings.

use bc_client_core::bay;
use bc_client_core::objectives::{Here, Objective, ObjectiveInput, Objectives, waypoint_at};
use bc_client_core::palette;
use bc_client_core::town as town_foot;
use bc_econ::wire::Place;
use bc_proto::NO_CHUNK;
use bc_proto::snapshot::{cover, own_flags};
use bc_sim::bodies::Body;
use bc_sim::colony::deck::{self, DeckPos};
use bc_sim::ground::Footing;
use bevy::prelude::*;
use bevy::text::LetterSpacing;
use bevy::ui_render::prelude::MaterialNode;

use crate::camera::MainCamera;
use crate::hud::{SHADOW, UiFont};
use crate::net::{GameClient, now_s};
use crate::page::Ui;
use crate::settings::SettingsRes;
use crate::ui_panel::{GLASS_DEEP, PanelMaterial, TICK};

/// Opens and closes the chart.
pub const MAP_KEY: KeyCode = KeyCode::KeyM;

const fn colour(hex: palette::Hex) -> Color {
    let [r, g, b] = hex.srgb();
    Color::srgb(r, g, b)
}

/// The objectives' own colour: a warmer yellow than the dock's amber.
pub const OBJECTIVE: Color = Color::srgb(1.0, 0.89, 0.36);
const WHITE: Color = colour(palette::WHITE);
const LABEL: Color = colour(palette::LABEL);

/// Whether the chart is open.
#[derive(Resource, Default)]
pub struct MapOpen(pub bool);

/// The objective on the HUD and its waypoint, as worked out this frame.
#[derive(Resource, Default)]
pub struct ObjectiveState {
    objectives: Objectives,
    pub current: Option<Objective>,
    /// The waypoint: where, and its name.
    pub waypoint: Option<(Vec3, String)>,
    /// What's marked on foot: in the town (or at the wheel there: `bc_client_core::town::Mark`), in the
    /// bay (`bc_client_core::bay::mark`), or on Bay Row (the pilot's own door).
    pub foot_mark: Option<String>,
    /// What the objectives were checked against.
    input: ObjectiveInput,
}

impl ObjectiveState {
    /// What the objectives were last checked against.
    pub fn input(&self) -> &ObjectiveInput {
        &self.input
    }
}

#[derive(Component)]
pub struct ObjectivePanel;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveText {
    Heading,
    Title,
    How,
}
#[derive(Component)]
pub struct Waypoint;
#[derive(Component)]
pub struct WaypointLabel;

pub fn setup_objectives(
    mut commands: Commands,
    font: Res<UiFont>,
    mut panels: ResMut<Assets<PanelMaterial>>,
) {
    let f = &*font;
    let plate = panels.add(PanelMaterial::glass(GLASS_DEEP, TICK));
    // The objective, top left under the status lines.
    commands
        .spawn((
            ObjectivePanel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(14.0),
                top: Val::Px(84.0),
                // A set width, not a max_width: the plate is measured round its text at the width
                // the text wraps to (under a max_width alone it came out a line or more short).
                width: Val::Px(380.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                row_gap: Val::Px(3.0),
                ..default()
            },
            MaterialNode(plate.clone()),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((
                ObjectiveText::Heading,
                Text::new(""),
                f.heading(10.0),
                TextColor(LABEL),
                LetterSpacing::Px(2.0),
            ));
            p.spawn((ObjectiveText::Title, Text::new(""), f.heading(14.0), TextColor(OBJECTIVE), SHADOW));
            p.spawn((ObjectiveText::How, Text::new(""), f.text(11.0), TextColor(WHITE)));
        });
    // The waypoint: the label over the diamond, the diamond on the point.
    commands
        .spawn((
            Waypoint,
            crate::hud::ClearOfPanels,
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            UiTransform { translation: Val2::percent(-50.0, -100.0), ..default() },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((
                WaypointLabel,
                // (A dark plate behind the words: over a pale wall or a bright street they'd wash out.)
                Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), ..default() },
                BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.6)),
                Text::new(""),
                f.heading(11.0),
                TextColor(OBJECTIVE),
                SHADOW,
                TextLayout::default().with_no_wrap(),
            ));
            p.spawn((Text::new("◆"), f.heading(16.0), TextColor(OBJECTIVE), SHADOW));
        });
}

/// M opens and closes the chart; it closes by itself when the pilot leaves the sector.
pub fn toggle_map(
    keys: Res<ButtonInput<KeyCode>>,
    ui: Res<Ui>,
    indoors: Res<crate::hangar::Indoors>,
    mut open: ResMut<MapOpen>,
) {
    let can = ui.playing() && !indoors.0 && !ui.on_foot;
    if !can {
        if open.0 {
            open.0 = false;
        }
        return;
    }
    if keys.just_pressed(MAP_KEY) && !ui.panel_open() {
        open.0 = !open.0;
    }
}

/// Where the objective's panel goes: the screen's top left (chasing, on foot), or, from the seat,
/// where the cockpit's monitors hang there, in the windscreen's lower left corner (the clear
/// box's, `bc_model::cockpit::CLEAR_YAW`/`CLEAR_PITCH`), narrower.
pub fn place_objective(
    chase: Res<crate::camera::Chase>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut panel: Query<(&mut Node, &mut UiTransform), With<ObjectivePanel>>,
) {
    use bc_model::cockpit::{CLEAR_PITCH, CLEAR_YAW};
    let corner = camera.single().ok().filter(|_| chase.in_cockpit()).and_then(|(cam, tf)| {
        let ahead = Vec3::new(-CLEAR_YAW.tan(), -CLEAR_PITCH.tan(), -1.0) * 10.0;
        cam.world_to_viewport(tf, tf.transform_point(ahead)).ok()
    });
    // (Up from the corner: its foot on it.)
    let (left, top, width, lift) = match corner {
        Some(c) => (Val::Px(c.x.round()), Val::Px(c.y.round()), Val::Px(300.0), -100.0),
        None => (Val::Px(14.0), Val::Px(84.0), Val::Px(380.0), 0.0),
    };
    let lift = Val2::percent(0.0, lift);
    for (mut node, mut ui) in &mut panel {
        if node.left != left || node.top != top || node.width != width {
            node.left = left;
            node.top = top;
            node.width = width;
        }
        if ui.translation != lift {
            ui.translation = lift;
        }
    }
}

/// Checks the objectives against what the pilot is doing, keeps what's done, and draws the
/// current one and its waypoint.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_objectives(
    game: NonSend<GameClient>,
    mut state: ResMut<ObjectiveState>,
    mut settings: ResMut<SettingsRes>,
    mut ui: ResMut<Ui>,
    indoors: Res<crate::hangar::Indoors>,
    open: Res<MapOpen>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut panel: Query<&mut Visibility, (With<ObjectivePanel>, Without<Waypoint>)>,
    mut texts: Query<(&ObjectiveText, &mut Text)>,
    mut marker: Query<(&mut Node, &mut Visibility), (With<Waypoint>, Without<ObjectivePanel>)>,
    mut label: Query<&mut Text, (With<WaypointLabel>, Without<ObjectiveText>)>,
    (onfoot, town_at, town_cars): (
        Res<crate::onfoot::OnFoot>,
        Res<crate::town::TownAt>,
        Res<crate::town::TownCars>,
    ),
) {
    let g = game.borrow();
    let core = &g.core;
    let now = now_s();
    let t = core.render_tick(now);
    let own = core.world.own.filter(|o| o.alive);
    let view = core.own_view().filter(|v| v.alive);
    let feet = crate::hud::footed(core);
    let survival = core.welcome.is_some_and(|w| w.survival);
    let in_sector = ui.playing() && !indoors.0 && !ui.on_foot;
    let landed_on = match (feet.footing, feet.body) {
        (Footing::Grounded, Body::Landmark(k)) => Some(k),
        _ => None,
    };
    let hidden = own.is_some_and(|o| o.cover == cover::HIDDEN);
    let in_spot = feet.spot.is_some() || crate::hud::hide_spot(core).is_some();
    let held = own
        .filter(|o| o.held != NO_CHUNK)
        .and_then(|o| core.world.objects.get(usize::from(o.held))?.as_ref())
        .map_or(0, |c| c.desc.mass_kg);
    // On foot: in the bay (riding the lift down, still), on Bay Row, or down in the town.
    let afoot = ui.playing() && ui.on_foot;
    let here = if !afoot {
        Here::Space
    } else if onfoot.deck.is_some() {
        Here::Deck
    } else if onfoot.town.is_some() {
        Here::Town
    } else {
        Here::Bay
    };
    let h = &core.hangar;
    let input = ObjectiveInput {
        survival,
        here,
        flying: in_sector && own.is_some(),
        landmarks: core.world.bodies.landmarks().len() as u8,
        rocks: !core.world.bodies.field.is_empty(),
        landed_on,
        hidden_on: match feet.body {
            Body::Landmark(k) if hidden && in_spot => Some(k),
            _ => None,
        },
        cargo_kg: own.map_or(0, |o| o.cargo_kg.iter().map(|kg| u32::from(*kg)).sum::<u32>()) + held,
        docked: own.is_some_and(|o| o.flags & own_flags::DOCKED != 0),
        drone_kills: core.world.drone_kills,
        sales: h.sales,
        standing: h.standing() > 0,
        armed: h.armed(),
        aces: h.aces_downed() > 0,
        smelting: h.smelting(),
        driving: onfoot.town.as_ref().is_some_and(|t| t.drive.is_some()),
        fares: h.fares,
        bounties: h.bounties,
        sound: h.sound(),
    };
    let (mut done, mut downed) = (settings.0.objectives_done, settings.0.drones_downed);
    let before = done;
    let current = state.objectives.step(&mut done, &mut downed, &input);
    if done != settings.0.objectives_done || downed != settings.0.drones_downed {
        settings.0.objectives_done = done;
        settings.0.drones_downed = downed;
    }
    // Say so when one is done.
    if let Some(o) = Objective::ALL.iter().find(|o| before & o.bit() == 0 && done & o.bit() != 0) {
        ui.toast(format!("OBJECTIVE DONE · {}", o.title(survival)));
    }
    let from = view.map_or(Vec3::ZERO, |v| v.pos);
    state.current = current;
    state.input = input;
    state.waypoint =
        if afoot { None } else { current.and_then(|o| waypoint_at(core, o.waypoint(), from, t)) };
    // In the town: the car to take, whoever's hailing, or the lift; and, with a fare aboard, the square
    // they asked for, whatever the objective.
    let mark = onfoot.town.as_ref().filter(|_| afoot).and_then(|t| {
        let at = t.feet();
        let mark = match (h.fare, current) {
            (Some((to, _)), _) => Some(town_foot::lift_mark(at, Some(to))),
            (None, Some(Objective::TakeACar)) => town_foot::cab_mark(at, &town_cars.taken),
            (None, Some(Objective::CarryAFare)) if t.drive.is_none() => {
                town_foot::cab_mark(at, &town_cars.taken)
            }
            (None, Some(Objective::CarryAFare)) => t.hailing.first().map(|(r, _)| town_foot::rider_mark(r)),
            (None, Some(Objective::UpToYourSuit)) => Some(town_foot::lift_mark(at, None)),
            _ => None,
        }?;
        let (p, far) = town_foot::mark_seen(&mark, at, town_at.s);
        Some((p, mark.name, far))
    });
    // In the bay: the place that leads on with the objective, till the pilot's at it (its prompt is up
    // then). Out on Bay Row: their own airlock's door, the way to all of them.
    let mark = mark.or_else(|| {
        let o = current.filter(|_| afoot && onfoot.seq == crate::onfoot::Seq::Walking && !ui.panel_open())?;
        if let Some(d) = &onfoot.deck {
            let door = deck::airlock(d.bay);
            let p = crate::base::frame(d.feet().s).transform_point(DeckPos { h: 3.4, ..door }.to_colony());
            let far = d.walker.eye().distance(door.walker());
            return (!d.at_door).then(|| (p, format!("BAY {:02}", d.bay), far));
        }
        if onfoot.town.is_some() || h.place != Some(Place::Hangar) || onfoot.focus == Some(o.spot()) {
            return None;
        }
        let (at, words) = bay::mark(o.spot(), onfoot.walker.feet);
        let far = at.distance(onfoot.walker.eye());
        Some((crate::hangar::BAY_ORIGIN + at, words.to_string(), far))
    });
    state.foot_mark = mark.as_ref().map(|m| m.1.clone());
    let shown = settings.0.objectives && ((in_sector && own.is_some()) || (afoot && current.is_some()));
    // The panel: hidden under the map, which lists them all.
    let want = if shown && current.is_some() && !open.0 { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut panel {
        v.set_if_neq(want);
    }
    if let Some(o) = current {
        let order = Objective::order(survival);
        let count = order.iter().filter(|o| o.available(&input)).count();
        let n = order.iter().filter(|x| x.available(&input) && done & x.bit() != 0).count();
        let progress =
            o.progress(&input, downed).map_or(String::new(), |(a, b)| format!("   {a}/{b}{}", unit(o)));
        let far = state.waypoint.as_ref().map(|(p, _)| p.distance(from)).or(mark.as_ref().map(|m| m.2));
        let dist = far.map_or(String::new(), |d| format!("   {}", km(d)));
        for (which, mut text) in &mut texts {
            let s = match which {
                // (The key that works where the pilot is: the chart, flying.)
                ObjectiveText::Heading => {
                    let keys = if afoot { "" } else { "   M - CHART" };
                    format!("OBJECTIVE {}/{count}{keys}", n + 1)
                }
                ObjectiveText::Title => format!("{}{progress}{dist}", o.title(survival)),
                // From where the pilot is: the way there first.
                ObjectiveText::How => o.how_from(survival, here),
            };
            if text.0 != s {
                text.0 = s;
            }
        }
    }

    // The waypoint in the world: on its point, or at the edge of the view toward it.
    let Ok((mut node, mut vis)) = marker.single_mut() else { return };
    let point = state.waypoint.clone().map(|(p, name)| (p, name, p.distance(from))).or(mark);
    // (A fare aboard is led on to their square with the objectives done, too.)
    let shown = (shown && !open.0) || (afoot && h.fare.is_some());
    let (Some((p, name, far)), true, Ok((cam, cam_tf))) = (point, shown, camera.single()) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let Some(rect) = cam.logical_viewport_rect() else { return };
    let words = format!("{name} {}", km(far));
    let on_screen = cam.world_to_viewport(cam_tf, p).ok().filter(|v| rect.contains(*v));
    let spot = on_screen.unwrap_or_else(|| {
        let local = cam_tf.affine().inverse().transform_point3(p);
        let d = Vec2::new(local.x, -local.y).try_normalize().unwrap_or(Vec2::Y);
        // (Its words, centred on it, whole.)
        let words = 0.5 * MARK_CHAR * words.chars().count() as f32 + 12.0;
        let half = (rect.half_size() - Vec2::new(words.max(70.0), 40.0)).max(Vec2::ONE);
        let reach = (half.x / d.x.abs().max(1e-4)).min(half.y / d.y.abs().max(1e-4));
        rect.center() + d * reach
    });
    node.left = Val::Px(spot.x);
    node.top = Val::Px(spot.y + 8.0);
    if let Ok(mut l) = label.single_mut()
        && l.0 != words
    {
        l.0 = words;
    }
    vis.set_if_neq(Visibility::Inherited);
}

/// About how wide a letter of a mark's words is, px.
const MARK_CHAR: f32 = 8.0;

pub fn km(d: f32) -> String {
    if d < 1_000.0 { format!("{d:.0} m") } else { format!("{:.1} km", d / 1_000.0) }
}

/// What an objective's progress counts.
fn unit(o: Objective) -> &'static str {
    match o {
        Objective::Mine => " KG",
        _ => "",
    }
}
