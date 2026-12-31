//! What's drawn round the sight, over the view (`docs/UI.md`, "The HUD in a suit"). From the seat it's
//! little: the torso's armour and the tank, an arc each side of the crosshair once they matter; the
//! dash has the rest (`instruments`). From outside there is no dash, so it's all here: in a fight a
//! ring round the sight (the armour, the boost, the heat), the weapons in a row under it and the suit's
//! silhouette in the corner; out of one, how fast, what's in the hold and what to do, and nothing in
//! the way.
//!
//! It shows the instruments' [`Readings`], sized by the view's height (`instruments::Scales`), and
//! follows the crosshair ([`SightAt`]), which from outside isn't always the middle of the view.

use bc_client_core::instruments::{Gauge, HURT, Tone};
use bc_model::cockpit::{DASH_TOP, RAIL_FOOT};
use bevy::prelude::*;
use bevy::text::LetterSpacing;
use bevy::ui_render::prelude::MaterialNode;

use crate::camera::{Chase, MainCamera};
use crate::hud::{AMBER, LABEL, RED, UiFont, WHITE};
use crate::instruments::{
    Gap, List, Place, Readings, SMALL_VIEW, TextSize, Word, columns, goal, put, silhouette, table, words,
};
use crate::ui_panel::PanelMaterial;

/// What's drawn round the sight.
#[derive(Component)]
pub struct Sight;

/// Something written over the view that the marks on the world keep clear of (`hud::keep_clear_of_panels`).
#[derive(Component)]
pub struct Covers;

/// Where the crosshair is, and whether there is one.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct SightAt {
    pub left: Val,
    pub top: Val,
    pub on: bool,
}

impl Default for SightAt {
    fn default() -> Self {
        Self { left: Val::Percent(50.0), top: Val::Percent(50.0), on: true }
    }
}

/// The top of the focus's bracket, in the middle (px), its colour and its middle, while it's in view: its
/// plate stands on it.
#[derive(Resource, Default)]
pub struct FocusAt(pub Option<(Vec2, Color, Vec2)>);

/// A dark plate behind words over the view.
pub const PLATE: Color = Color::srgba(0.016, 0.039, 0.071, 0.72);

/// The rings: the torso's armour on the left, the tank on the right, the heat under the sight.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    Armour,
    Tank,
    Heat,
}
const RINGS: [Ring; 3] = [Ring::Armour, Ring::Tank, Ring::Heat];

/// The rings' radius (px at 900 high): from outside, and from the seat; and how thick they are.
const OUTSIDE: f32 = 212.0;
const SEAT: f32 = 164.0;
const THICK: f32 = 9.0;

/// The pieces, each placed and shown by [`update_sight`].
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    Ring(Ring),
    /// Its number and name: a point at the sight, and the words standing off it.
    At(Ring),
    Off(Ring),
    /// How fast and how hard, by the ring in a fight; how fast alone, under the sight, out of one.
    Pace(bool),
    PaceOff(bool),
    Calm,
    Weapons,
    Suit,
    Hold,
    Goal,
    How,
    Focus,
    FocusBar,
    Prompt,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Number(Ring),
    Name(Ring),
    How,
    Target,
    Range,
    Doing,
    Key,
    Press,
}

fn point() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Px(0.0),
        height: Val::Px(0.0),
        align_items: AlignItems::Center,
        ..default()
    }
}

fn plate(x: f32, y: f32) -> (Node, BackgroundColor) {
    let node = Node {
        padding: UiRect::axes(Val::Px(x), Val::Px(y)),
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    };
    (node, BackgroundColor(PLATE))
}

/// Across the view, `from` its top or its foot (%), what's in it in the middle.
fn across(top: Val, bottom: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        top,
        bottom,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(6.0),
        ..default()
    }
}

/// Spawns it, hidden (`hud::show_hud` shows it in the world).
pub fn spawn_sight(commands: &mut Commands, f: &UiFont, mats: &mut Assets<PanelMaterial>) {
    const S: Place = Place::Sight;
    let full = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..default()
    };
    let num = |size: f32, c: Color| words(S, f.text(size), size, c, Justify::Center);
    let name =
        |size: f32, c: Color| (words(S, f.heading(size), size, c, Justify::Center), LetterSpacing::Px(1.5));
    commands.spawn((Sight, full, Visibility::Hidden)).with_children(|p| {
        for ring in RINGS {
            let (middle, half, segments, back) = match ring {
                Ring::Armour => (std::f32::consts::PI, std::f32::consts::FRAC_PI_4, 20, false),
                Ring::Tank => (0.0, std::f32::consts::FRAC_PI_4, 20, true),
                Ring::Heat => (std::f32::consts::FRAC_PI_2, 0.56, 14, true),
            };
            p.spawn((
                Piece::Ring(ring),
                Node { position_type: PositionType::Absolute, ..default() },
                UiTransform { translation: Val2::percent(-50.0, -50.0), ..default() },
                MaterialNode(
                    mats.add(PanelMaterial::arc(WHITE, LABEL, 1.0, middle, half, segments, THICK, back)),
                ),
                Visibility::Hidden,
            ));
            p.spawn((Piece::At(ring), point(), Visibility::Hidden)).with_children(|p| {
                let (mut node, back) = plate(8.0, 1.0);
                node.flex_direction = FlexDirection::Column;
                node.align_items = match ring {
                    Ring::Armour => AlignItems::FlexEnd,
                    Ring::Tank => AlignItems::FlexStart,
                    Ring::Heat => AlignItems::Center,
                };
                p.spawn((Piece::Off(ring), node, BackgroundColor(back.0.with_alpha(0.86)))).with_children(
                    |p| {
                        p.spawn((
                            Say::Number(ring),
                            num(if ring == Ring::Heat { 20.0 } else { 46.0 }, WHITE),
                        ));
                        p.spawn((Say::Name(ring), name(13.0, LABEL)));
                    },
                );
            });
        }
        for right in [false, true] {
            p.spawn((Piece::Pace(right), point(), Visibility::Hidden)).with_children(|p| {
                let (mut node, back) = plate(7.0, 1.0);
                node.column_gap = Val::Px(6.0);
                node.align_items = AlignItems::Baseline;
                p.spawn((Piece::PaceOff(right), node, back)).with_children(|p| {
                    p.spawn((if right { Word::G } else { Word::Speed }, num(24.0, WHITE)));
                    let mut unit = p.spawn(name(12.0, LABEL));
                    if right {
                        unit.insert(Word::GUnit);
                    } else {
                        unit.insert(Text::new("M/S"));
                    }
                });
            });
        }
        p.spawn((Piece::Calm, across(Val::Auto, Val::Percent(5.0)), Visibility::Hidden)).with_children(|p| {
            let (mut node, back) = plate(10.0, 1.0);
            node.column_gap = Val::Px(8.0);
            node.align_items = AlignItems::Baseline;
            p.spawn((node, back, Covers)).with_children(|p| {
                p.spawn((Word::Speed, num(38.0, WHITE)));
                p.spawn(name(14.0, LABEL)).insert(Text::new("M/S"));
            });
        });
        // The weapons, what to do about them over them.
        p.spawn((Piece::Weapons, across(Val::Auto, Val::Percent(3.5)), Visibility::Hidden)).with_children(
            |p| {
                p.spawn((Word::Arms, words(S, f.text(13.0), 13.0, LABEL, Justify::Center)));
                let (mut node, back) = plate(16.0, 6.0);
                node.align_items = AlignItems::FlexStart;
                p.spawn((node, back, Covers, Gap(S, 30.0))).with_children(|p| columns(p, f, mats, S, 104.0));
            },
        );
        // The suit, bottom left; the hold, bottom right.
        let corner = |left: Val, right: Val| Node {
            position_type: PositionType::Absolute,
            left,
            right,
            bottom: Val::Percent(4.0),
            align_items: AlignItems::FlexEnd,
            column_gap: Val::Px(14.0),
            ..default()
        };
        p.spawn((Piece::Suit, corner(Val::Percent(2.2), Val::Auto), Covers, Visibility::Hidden))
            .with_children(|p| {
                silhouette(p, S);
                p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() })
                    .with_children(|p| {
                        p.spawn((Word::Suit, words(S, f.text(13.0), 13.0, LABEL, Justify::Left)));
                        table(p, f, mats, S, List::Hurt, HURT, 54.0, Vec2::ZERO);
                    });
            });
        p.spawn((Piece::Hold, corner(Val::Auto, Val::Percent(2.2)), Covers, Visibility::Hidden))
            .with_children(|p| {
                p.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    row_gap: Val::Px(4.0),
                    ..default()
                })
                .with_children(|p| {
                    p.spawn((Word::Hold, words(S, f.text(13.0), 13.0, AMBER, Justify::Right)));
                    table(p, f, mats, S, List::Hold, 2, 44.0, Vec2::new(96.0, 7.0));
                });
            });
        // What to do: a line across the top, how under it for a while, and the Orrery's word or the law's.
        p.spawn((Piece::Goal, across(Val::Percent(2.2), Val::Auto), Visibility::Hidden)).with_children(|p| {
            let (mut node, back) = plate(12.0, 3.0);
            node.column_gap = Val::Px(12.0);
            p.spawn((node, back, Covers)).with_children(|p| goal(p, f, S));
            p.spawn((Word::Rail, name(13.0, LABEL)));
        });
        p.spawn((Piece::How, across(Val::Percent(8.5), Val::Auto), Visibility::Hidden)).with_children(|p| {
            let (mut node, back) = plate(12.0, 5.0);
            node.max_width = Val::Percent(56.0);
            p.spawn((node, back, Covers)).with_children(|p| {
                // (It wraps; the rest are lines.)
                p.spawn((Say::How, words(S, f.text(14.0), 14.0, WHITE, Justify::Center)))
                    .insert(TextLayout::new(Justify::Center, LineBreak::WordBoundary));
            });
        });
        // The focus's plate, standing on its bracket: who, how whole, how far.
        p.spawn((
            Piece::Focus,
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(PLATE),
            UiTransform { translation: Val2::percent(-50.0, -100.0), ..default() },
            Covers,
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(10.0), ..default() })
                .with_children(|p| {
                    p.spawn((Say::Target, words(S, f.heading(16.0), 16.0, AMBER, Justify::Left)));
                    p.spawn((
                        Piece::FocusBar,
                        MaterialNode(mats.add(PanelMaterial::bar(12, 12, AMBER, LABEL.with_alpha(0.25)))),
                        Node { width: Val::Px(80.0), height: Val::Px(8.0), ..default() },
                        crate::instruments::Sized(S, Vec2::new(80.0, 8.0)),
                    ));
                    p.spawn((Say::Range, words(S, f.text(16.0), 16.0, WHITE, Justify::Left)));
                });
            p.spawn((Say::Doing, words(S, f.heading(12.0), 12.0, AMBER, Justify::Center)));
        });
        // What to press here, now.
        p.spawn((Piece::Prompt, across(Val::Auto, Val::Percent(26.0)), Visibility::Hidden)).with_children(
            |p| {
                let (mut node, back) = plate(12.0, 5.0);
                node.column_gap = Val::Px(10.0);
                p.spawn((node, back, Covers)).with_children(|p| {
                    let cap = Node {
                        border: UiRect::all(Val::Px(1.0)),
                        padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)),
                        ..default()
                    };
                    p.spawn((
                        Say::Key,
                        words(S, f.text(15.0), 15.0, AMBER, Justify::Center),
                        cap,
                        BorderColor::all(AMBER),
                    ));
                    p.spawn((Say::Press, words(S, f.heading(16.0), 16.0, WHITE, Justify::Left)));
                });
            },
        );
    });
}

/// How a ring's lit: white, amber or red as it warns (`Gauge::store`, `Gauge::load`).
fn ring_colour(g: &Gauge) -> Color {
    match g.tone {
        Tone::Amber => AMBER,
        Tone::Red => RED,
        _ => WHITE,
    }
}

/// Places it all round the sight and shows what matters now.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_sight(
    readings: Res<Readings>,
    chase: Res<Chase>,
    at: Res<SightAt>,
    focus: Res<FocusAt>,
    camera: Query<&Camera, With<MainCamera>>,
    mut pieces: Query<(&Piece, &mut Node, &mut Visibility, Option<&mut UiTransform>), Without<Say>>,
    rings: Query<(&Piece, &MaterialNode<PanelMaterial>)>,
    mut said: Query<(&Say, &mut Text, &mut TextColor, &mut Node, &mut TextSize), Without<Piece>>,
    mut mats: ResMut<Assets<PanelMaterial>>,
    mut drawn: Local<[Option<(u32, Color, u32)>; 4]>,
) {
    let r = &readings.0;
    let seat = chase.in_cockpit();
    let flying = !r.flight.rows.is_empty() && at.on;
    let Some(view) = camera.single().ok().and_then(Camera::logical_viewport_size) else { return };
    let k = view.y / 900.0;
    let radius = if seat { SEAT } else { OUTSIDE } * k;
    let thick = (THICK * k).clamp(5.0, 14.0);
    let torso = Gauge::store(r.parts[bc_proto::Part::Torso as usize], 20);
    let row = |i: usize| r.flight.rows.get(i).and_then(|row| row.gauge.map(|g| (row.label.as_str(), g)));
    let reading = |ring: Ring| match ring {
        Ring::Armour => ("ARMOUR", torso),
        Ring::Tank => row(0).unwrap_or(("BOOST", Gauge::store(1.0, 20))),
        Ring::Heat => row(1).unwrap_or(("HEAT", Gauge::load(0.0, 14))),
    };
    let up = |ring: Ring| {
        let g = reading(ring).1;
        flying
            && match ring {
                Ring::Heat => !seat && (g.full > 0.6 || (r.fight && g.full > 0.05)),
                // (Out of a fight the dash and the silhouette say how whole the suit is, till it's low.)
                Ring::Armour => r.fight || g.full < 0.5,
                Ring::Tank => r.fight || g.full < 0.98,
            }
    };
    let hard = r.flight.dials.get(1).is_some_and(|d| matches!(d.gauge.tone, Tone::Amber | Tone::Red));
    for (piece, mut node, mut vis, mut turn) in &mut pieces {
        let on = match *piece {
            Piece::Ring(ring) => up(ring),
            // Its number in a fight, or when it's low.
            // (The heat's stands where a small view has the weapons' notes.)
            Piece::At(ring) => {
                up(ring)
                    && (r.fight || ring_colour(&reading(ring).1) != WHITE)
                    && !(ring == Ring::Heat && view.y < SMALL_VIEW)
            }
            Piece::Off(_) | Piece::PaceOff(_) => true,
            Piece::Pace(g) => flying && !seat && (r.fight || (g && hard)),
            Piece::Calm => flying && !seat && !r.fight,
            Piece::Weapons => flying && !seat && r.fight,
            Piece::Suit => flying && !seat,
            Piece::Hold => flying && !seat && !r.fight,
            Piece::Goal => !seat && !(r.goal.title.is_empty() && r.orrery.is_empty() && r.law.is_none()),
            Piece::How => !r.goal.how.is_empty(),
            Piece::Focus => flying && r.target.is_some() && focus.0.is_some(),
            Piece::FocusBar => r.target.is_some(),
            Piece::Prompt => r.prompt.is_some(),
        };
        vis.set_if_neq(match on {
            false => Visibility::Hidden,
            true => Visibility::Inherited,
        });
        if !on {
            continue;
        }
        let mut want = node.clone();
        let mut lift = None;
        let stand = 12.0 * k + thick;
        match *piece {
            Piece::Ring(_) => {
                let d = 2.0 * (radius + thick * 0.5 + 4.0);
                (want.left, want.top) = (at.left, at.top);
                (want.width, want.height) = (Val::Px(d), Val::Px(d));
            }
            // From outside beside the ring's middle; from the seat, where there's less room, by its foot.
            Piece::At(ring) => {
                (want.left, want.top) = (at.left, at.top);
                want.justify_content = match ring {
                    Ring::Armour => JustifyContent::FlexEnd,
                    Ring::Tank => JustifyContent::FlexStart,
                    Ring::Heat => JustifyContent::Center,
                };
                lift = Some(match ring {
                    Ring::Heat => radius + stand + 12.0 * k,
                    _ if seat => radius * 0.86,
                    _ => 0.0,
                });
            }
            Piece::Off(ring) => {
                let off = Val::Px(if seat { radius * 0.72 } else { radius + stand });
                want.margin = match ring {
                    Ring::Armour => UiRect::right(off),
                    Ring::Tank => UiRect::left(off),
                    Ring::Heat => UiRect::ZERO,
                };
            }
            Piece::Pace(right) => {
                (want.left, want.top) = (at.left, at.top);
                want.justify_content =
                    if right { JustifyContent::FlexStart } else { JustifyContent::FlexEnd };
                lift = Some(radius * 0.84);
            }
            Piece::PaceOff(right) => {
                let off = Val::Px(radius * 0.78);
                want.margin = if right { UiRect::left(off) } else { UiRect::right(off) };
            }
            Piece::How => want.top = Val::Percent(if seat { RAIL_FOOT * 100.0 + 2.0 } else { 8.5 }),
            Piece::Prompt => {
                want.bottom = Val::Percent(if seat { (1.0 - DASH_TOP) * 100.0 + 9.0 } else { 26.0 });
            }
            Piece::Focus => {
                if let Some((p, ..)) = focus.0 {
                    (want.left, want.top) = (Val::Px(p.x), Val::Px(p.y));
                }
            }
            _ => {}
        }
        if *node != want {
            *node = want;
        }
        if let (Some(y), Some(turn)) = (lift, turn.as_mut()) {
            let t = Val2::px(0.0, y);
            if turn.translation != t {
                turn.translation = t;
            }
        }
    }
    // The arcs, only as a segment lights or goes out.
    for (piece, mat) in &rings {
        let (slot, g) = match *piece {
            Piece::Ring(ring) => (ring as usize, reading(ring).1),
            Piece::FocusBar => {
                let armour = r.target.as_ref().map_or(0.0, |t| t.armour);
                (3, Gauge::new(armour, 12, Tone::Amber))
            }
            _ => continue,
        };
        let c = ring_colour(&g);
        let key = ((g.full * 100.0).round() as u32, c, thick.to_bits());
        if drawn[slot] == Some(key) {
            continue;
        }
        drawn[slot] = Some(key);
        if let Some(mut m) = mats.get_mut(&mat.0) {
            if slot == 3 {
                *m = PanelMaterial::bar(g.segments, g.lit(), c, LABEL.with_alpha(0.25));
            } else {
                m.set_arc(c, LABEL.with_alpha(0.28), g.full, thick);
            }
        }
    }
    for (say, mut text, mut color, mut node, mut font) in &mut said {
        let target = r.target.as_ref();
        let (s, c) = match *say {
            Say::Number(ring) => {
                let g = reading(ring).1;
                (format!("{:.0}", g.full * 100.0), ring_colour(&g))
            }
            Say::Name(ring) => {
                let (name, g) = reading(ring);
                let c = ring_colour(&g);
                (name.to_string(), if c == WHITE { LABEL } else { c })
            }
            Say::How => (r.goal.how.clone(), WHITE),
            Say::Target => (target.map_or(String::new(), |t| t.name.clone()), focus.0.map_or(AMBER, |f| f.1)),
            Say::Range => (target.map_or(String::new(), |t| t.range.clone()), WHITE),
            Say::Doing => (target.map_or(String::new(), |t| t.said.clone()), AMBER),
            Say::Key => (r.prompt.as_ref().map_or(String::new(), |p| p.0.to_string()), AMBER),
            Say::Press => (r.prompt.as_ref().map_or(String::new(), |p| p.1.clone()), WHITE),
        };
        // The seat's are smaller, the dash has them too.
        if let Say::Number(ring) = *say
            && ring != Ring::Heat
        {
            let size = if seat { 22.0 } else { 46.0 };
            if font.1 != size {
                font.1 = size;
            }
        }
        if *say == Say::Doing {
            let want = if s.is_empty() { Display::None } else { Display::Flex };
            if node.display != want {
                node.display = want;
            }
        }
        put(&mut text, &mut color, &s, c);
    }
}
