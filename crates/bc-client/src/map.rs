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

use crate::camera::MainCamera;
use crate::hud::{AMBER, SHADOW, UiFont};
use crate::instruments::{Place as Placed, words};
use crate::net::{GameClient, now_s};
use crate::page::{Panel, Ui};
use crate::settings::SettingsRes;
use crate::sight::PLATE;

/// Opens and closes the chart.
pub const MAP_KEY: KeyCode = KeyCode::KeyM;

const fn colour(hex: palette::Hex) -> Color {
    let [r, g, b] = hex.srgb();
    Color::srgb(r, g, b)
}

/// The objectives' own colour: a warmer yellow than the dock's amber.
pub const OBJECTIVE: Color = Color::srgb(1.0, 0.89, 0.36);
const WHITE: Color = colour(palette::WHITE);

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
    /// How to do it is up to read.
    pub how_up: bool,
    /// Where the objective's ◆ is drawn, flying: nothing else there needs a name.
    pub marked: Option<Vec3>,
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
    Title,
    Far,
    How,
}
/// The plate its how stands on.
#[derive(Component)]
pub struct ObjectiveHow;
#[derive(Component)]
pub struct Waypoint;
#[derive(Component)]
pub struct WaypointLabel;

pub fn setup_objectives(mut commands: Commands, font: Res<UiFont>) {
    let f = &*font;
    // The objective on foot: a line across the top, as the HUD's in a suit is
    // (`instruments::Readings::goal`), and under it, for a while, how.
    let plate = |gap: f32, x: f32, y: f32| {
        (
            Node {
                align_items: AlignItems::Center,
                max_width: Val::Percent(56.0),
                column_gap: Val::Px(gap),
                padding: UiRect::axes(Val::Px(x), Val::Px(y)),
                ..default()
            },
            // (Darker than the sight's: over the bay's yellow rails and pale walls.)
            BackgroundColor(PLATE.with_alpha(0.93)),
        )
    };
    let line = |which, size, color| (which, words(Placed::Sight, f.text(size), size, color, Justify::Center));
    commands
        .spawn((
            ObjectivePanel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Percent(2.2),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn(plate(12.0, 12.0, 3.0)).with_children(|p| {
                p.spawn((
                    ObjectiveText::Title,
                    words(Placed::Sight, f.heading(19.0), 19.0, AMBER, Justify::Left),
                    LetterSpacing::Px(1.5),
                ));
                p.spawn(line(ObjectiveText::Far, 19.0, WHITE));
            });
            p.spawn((ObjectiveHow, plate(0.0, 12.0, 5.0))).with_children(|p| {
                p.spawn(line(ObjectiveText::How, 16.0, WHITE))
                    .insert(TextLayout::new(Justify::Center, LineBreak::WordBoundary));
            });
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
    mut how: Query<&mut Node, (With<ObjectiveHow>, Without<Waypoint>)>,
    mut texts: Query<(&ObjectiveText, &mut Text)>,
    mut marker: Query<(&mut Node, &mut Visibility), (With<Waypoint>, Without<ObjectivePanel>)>,
    mut label: Query<&mut Text, (With<WaypointLabel>, Without<ObjectiveText>)>,
    (onfoot, town_at, town_cars): (
        Res<crate::onfoot::OnFoot>,
        Res<crate::town::TownAt>,
        Res<crate::town::TownCars>,
    ),
    (chase, mut readings, focus): (
        Res<crate::camera::Chase>,
        ResMut<crate::instruments::Readings>,
        Res<crate::sight::FocusAt>,
    ),
    (time, hints, mut since): (
        Res<Time<Real>>,
        Res<crate::settings::HintState>,
        Local<(Option<(Objective, Here)>, f64)>,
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
        unarmed: h.unarmed(),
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
    // Say so when one is done (but not that the suit's mended, or they've come up to it, if it was
    // never to do).
    let news = |o: &&Objective| {
        before & o.bit() == 0
            && done & o.bit() != 0
            && (!matches!(o, Objective::Mend | Objective::UpToYourSuit) || state.current == Some(**o))
    };
    if let Some(o) = Objective::ALL.iter().find(news) {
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
            (None, Some(Objective::UpToYourSuit)) => {
                Some(town_foot::Mark { name: "LIFT TO YOUR BAY".into(), ..town_foot::lift_mark(at, None) })
            }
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
    // Its line, on foot: nothing under a terminal or the menu.
    let want = if shown && afoot && current.is_some() && !open.0 && ui.panel == Panel::None {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut panel {
        v.set_if_neq(want);
    }
    state.how_up = false;
    if let Some(o) = current {
        let progress =
            o.progress(&input, downed).map_or(String::new(), |(a, b)| format!("   {a}/{b}{}", unit(o)));
        let far = state.waypoint.as_ref().map(|(p, _)| p.distance(from)).or(mark.as_ref().map(|m| m.2));
        // A line; how, for a while as it changes or as the pilot comes somewhere else.
        if since.0 != Some((o, here)) {
            *since = (Some((o, here)), now);
        }
        // (How to walk or fly at all comes first, and this waits for it.)
        let hinted = hints.first_up(&ui);
        if hinted {
            since.1 += time.delta_secs_f64();
        }
        let title = format!("{}{progress}", o.title(survival));
        let far = far.map_or(String::new(), km);
        let secs = if afoot { HOW_ON_FOOT_SECS } else { HOW_SECS };
        // (From where the pilot is: the way there first.)
        let words = if now - since.1 < secs && !hinted { o.how_from(survival, here) } else { String::new() };
        state.how_up = shown && !words.is_empty();
        if shown && !afoot {
            readings.goal = bc_client_core::instruments::Goal { title, far, how: words };
        } else if shown {
            for mut n in &mut how {
                let want = if words.is_empty() { Display::None } else { Display::Flex };
                if n.display != want {
                    n.display = want;
                }
            }
            for (which, mut text) in &mut texts {
                let s = match which {
                    ObjectiveText::Title => &title,
                    ObjectiveText::Far => &far,
                    // (Kept as it goes: the plate's gone with it.)
                    ObjectiveText::How if words.is_empty() => continue,
                    ObjectiveText::How => &words,
                };
                if text.0 != *s {
                    text.0.clone_from(s);
                }
            }
        }
    } else {
        since.0 = None;
    }

    // The waypoint in the world: on its point, or at the edge of the view toward it.
    state.marked = None;
    let Ok((mut node, mut vis)) = marker.single_mut() else { return };
    let point = state.waypoint.clone().map(|(p, name)| (p, name, p.distance(from))).or(mark);
    // (A fare aboard is led on to their square with the objectives done, too.)
    let shown = ((shown && !open.0) || (afoot && h.fare.is_some())) && !(afoot && ui.panel != Panel::None);
    let (Some((p, name, far)), true, Ok((cam, cam_tf))) = (point, shown, camera.single()) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let Some(rect) = cam.logical_viewport_rect() else { return };
    let rect = crate::hud::clear_view(rect, chase.in_cockpit() && !afoot);
    let words = format!("{name} {}", km(far));
    let on_screen = cam.world_to_viewport(cam_tf, p).ok().filter(|v| rect.contains(*v));
    // The drone the HUD's focus is on: its plate says as much.
    if let (Some(at), Some((_, _, middle))) = (on_screen, focus.0)
        && at.distance(middle) < 24.0
    {
        vis.set_if_neq(Visibility::Hidden);
        return;
    }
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
    state.marked = (!afoot).then_some(p);
    vis.set_if_neq(Visibility::Inherited);
}

/// How long the HUD says how to do what's next, s: flying, and on foot (where there's time to read, and
/// it's a new pilot's).
const HOW_SECS: f64 = 12.0;
const HOW_ON_FOOT_SECS: f64 = 25.0;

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
