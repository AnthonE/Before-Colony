//! The instruments (`docs/UI.md`, "The HUD in a suit"): the readouts on the cockpit's dash, drawn into
//! the texture its screens show ([`spawn_instruments`]), and the pieces they share with the view from
//! outside (`sight`). What they show are the [`Readings`] (`bc_client_core::instruments`): the game
//! reads them off the suit (`hud::update_hud`), the showcase makes them up, and
//! [`update_instruments`] draws them, wherever they are ([`Place`]): a weapon a column, the suit its
//! silhouette and what's hurt, its gauges bars.
//!
//! Each thing drawn keeps its size at a scale of 1, and is drawn at its place's ([`fit_instruments`]):
//! a screen's content as large as it fits the screen, the sight's by the view's height. In a small view
//! ([`SMALL_VIEW`]) the dash says less, larger.

use bc_client_core::instruments::{COLUMNS, Column, GAUGES, Gauge, HURT, Row, Tone, fit};
use bc_model::cockpit::{Screen, Show, TEXTURE};
use bc_proto::Part;
use bevy::prelude::*;
use bevy::text::LetterSpacing;
use bevy::ui_render::prelude::MaterialNode;

use crate::camera::MainCamera;
use crate::hud::{AMBER, CYAN, GREEN, LABEL, ORRERY_PINK, RED, SHADOW, UiFont, WHITE};
use crate::ui_panel::PanelMaterial;

/// The instruments on the cockpit's screens.
#[derive(Component)]
pub struct Instruments;

/// The instruments' readings (`bc_client_core::instruments`): the game reads them off the suit
/// (`hud::update_hud`), the showcase makes them up; [`update_instruments`] draws them.
#[derive(Resource, Default, Deref, DerefMut)]
pub struct Readings(pub bc_client_core::instruments::Readings);

/// Where something's drawn: on one of the dash's screens, or over the view round the sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    On(Show),
    Sight,
}

impl Place {
    fn index(self) -> usize {
        match self {
            Place::On(s) => s as usize,
            Place::Sight => 5,
        }
    }
}

/// How large each place's things are drawn, and whether the view's small.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct Scales {
    of: [f32; 6],
    pub small: bool,
}

impl Default for Scales {
    fn default() -> Self {
        Self { of: [2.0, 2.0, 2.0, 2.0, 2.0, 1.0], small: false }
    }
}

impl Scales {
    pub fn at(&self, p: Place) -> f32 {
        self.of[p.index()]
    }

    /// The size text of `base` px is drawn at in `p`: never too small to read over the view, and larger on
    /// the dash in a small view.
    pub fn font(&self, p: Place, base: f32) -> f32 {
        let k = self.at(p);
        match p {
            Place::Sight => (base * k).max(11.0),
            Place::On(_) if self.small => base * k * SMALL_TEXT,
            Place::On(_) => base * k,
        }
    }
}

/// Under this height (px) a view's small: the dash leaves out the names and the numbers its bars and
/// its silhouette say already, and draws what's left larger.
pub const SMALL_VIEW: f32 = 620.0;
const SMALL_TEXT: f32 = 1.45;

/// A text's place and size (px at a scale of 1).
#[derive(Component, Clone, Copy)]
pub struct TextSize(pub Place, pub f32);
/// A box's place and size (px at a scale of 1; 0 leaves that side as it is), or its least width.
#[derive(Component, Clone, Copy)]
pub struct Sized(pub Place, pub Vec2);
#[derive(Component, Clone, Copy)]
pub struct Least(pub Place, pub f32);
/// How far apart what's in a box is (px at a scale of 1).
#[derive(Component, Clone, Copy)]
pub struct Gap(pub Place, pub f32);
/// Left out in a small view.
#[derive(Component)]
pub struct Large;

/// A block of the suit's silhouette, coloured by its part's armour.
#[derive(Component, Clone, Copy)]
pub struct PartBlock(Part);
const SILHOUETTE: Vec2 = Vec2::new(46.0, 80.0);

/// A weapon's column (or the target's, or the hold's), by where and which, and its cells.
#[derive(Component, Clone, Copy)]
pub struct ColumnOf(Place, u8);
/// A table of rows: the suit's hurt parts, its gauges, the hold.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum List {
    Hurt,
    Gauges,
    Hold,
}
#[derive(Component, Clone, Copy)]
pub struct RowOf(List, u8);
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Key,
    Head,
    Big,
    Bar,
    State,
}
#[derive(Component, Clone, Copy)]
pub struct ColumnCell(Place, u8, Cell);
#[derive(Component, Clone, Copy)]
pub struct RowCell(List, u8, Cell);

/// The words that aren't in a table.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// The speed, the G, and the G's unit (it says when flight assist holds the pilot under theirs).
    Speed,
    G,
    GUnit,
    /// What's broken in the suit and what it's under, and how it stands.
    Suit,
    /// What to do about the arms, what's in the rack and what's in hand; that last alone.
    Arms,
    Hold,
    /// The objective, how far off it is, and the Orrery's word or the law's under it.
    Goal,
    Far,
    Rail,
}

fn tone(t: Tone) -> Color {
    match t {
        Tone::Plain => WHITE,
        Tone::Label => LABEL,
        Tone::Dim => LABEL.with_alpha(0.5),
        Tone::Cyan => CYAN,
        Tone::Amber => AMBER,
        Tone::Red => RED,
        Tone::Green => GREEN,
    }
}

/// What a gauge is lit in: white, unless it warns.
pub fn lit(t: Tone) -> Color {
    if t == Tone::Cyan { WHITE } else { tone(t) }
}

fn bar_look(g: &Gauge) -> PanelMaterial {
    PanelMaterial::bar(g.segments, g.lit(), lit(g.tone), LABEL.with_alpha(0.2))
}

/// A text in `place`, `size` px at its scale of 1.
pub fn words(place: Place, font: TextFont, size: f32, color: Color, justify: Justify) -> impl Bundle {
    (
        Text::new(""),
        font,
        TextSize(place, size),
        TextColor(color),
        SHADOW,
        TextLayout::new(justify, LineBreak::NoWrap),
    )
}

fn row(gap: f32, align: AlignItems) -> Node {
    Node { flex_direction: FlexDirection::Row, align_items: align, column_gap: Val::Px(gap), ..default() }
}

fn stack(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(gap), ..default() }
}

/// The suit's silhouette: head, torso and backpack, arms and legs.
pub fn silhouette(p: &mut ChildSpawnerCommands, place: Place) {
    let block = |part: Part, x: f32, y: f32, w: f32, h: f32| {
        (
            PartBlock(part),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(x),
                top: Val::Percent(y),
                width: Val::Percent(w),
                height: Val::Percent(h),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::NONE),
        )
    };
    p.spawn((
        Node { width: Val::Px(SILHOUETTE.x), height: Val::Px(SILHOUETTE.y), flex_shrink: 0.0, ..default() },
        Sized(place, SILHOUETTE),
    ))
    .with_children(|s| {
        // The anime's proportions: a small head, a short torso, legs three-fifths of the height.
        s.spawn(block(Part::Backpack, 24.0, 8.0, 52.0, 9.0));
        s.spawn(block(Part::Head, 38.0, 0.0, 24.0, 12.0));
        s.spawn(block(Part::Torso, 27.0, 15.0, 46.0, 29.0));
        s.spawn(block(Part::ArmL, 2.0, 16.0, 21.0, 35.0));
        s.spawn(block(Part::ArmR, 77.0, 16.0, 21.0, 35.0));
        s.spawn(block(Part::Legs, 27.0, 46.0, 21.0, 54.0));
        s.spawn(block(Part::Legs, 52.0, 46.0, 21.0, 54.0));
    });
}

/// A table of `list` in `place`: a word, a bar `bar` px (0 wide: none) and a number a row.
#[allow(clippy::too_many_arguments)]
pub fn table(
    p: &mut ChildSpawnerCommands,
    f: &UiFont,
    mats: &mut Assets<PanelMaterial>,
    place: Place,
    list: List,
    rows: usize,
    label: f32,
    bar: Vec2,
) {
    p.spawn(stack(3.0)).with_children(|p| {
        for i in 0..rows as u8 {
            p.spawn((
                RowOf(list, i),
                Gap(place, 8.0),
                Node { display: Display::None, ..row(8.0, AlignItems::Center) },
            ))
            .with_children(|r| {
                r.spawn((
                    RowCell(list, i, Cell::Head),
                    words(place, f.heading(14.0), 14.0, LABEL, Justify::Left),
                    Node { min_width: Val::Px(label), ..default() },
                    Least(place, label),
                ));
                if bar.x > 0.0 {
                    r.spawn((
                        RowCell(list, i, Cell::Bar),
                        MaterialNode(mats.add(bar_look(&Gauge::new(0.0, 16, Tone::Cyan)))),
                        Node { width: Val::Px(bar.x), height: Val::Px(bar.y), ..default() },
                        Sized(place, bar),
                    ));
                }
                let mut value = r.spawn((
                    RowCell(list, i, Cell::Big),
                    words(place, f.text(18.0), 18.0, WHITE, Justify::Left),
                ));
                if list == List::Gauges {
                    value.insert(Large);
                }
                r.spawn((
                    RowCell(list, i, Cell::State),
                    words(place, f.heading(12.0), 12.0, LABEL, Justify::Left),
                    Large,
                ));
            });
        }
    });
}

/// The weapons' columns in `place`, `width` px each.
pub fn columns(
    p: &mut ChildSpawnerCommands,
    f: &UiFont,
    mats: &mut Assets<PanelMaterial>,
    place: Place,
    width: f32,
) {
    for i in 0..COLUMNS as u8 {
        p.spawn((
            ColumnOf(place, i),
            Node { display: Display::None, min_width: Val::Px(width), ..stack(3.0) },
            Least(place, width),
        ))
        .with_children(|c| {
            c.spawn((Gap(place, 5.0), row(5.0, AlignItems::Center))).with_children(|head| {
                // What to press, as a key (`docs/UI.md`, rule 8).
                head.spawn((
                    ColumnCell(place, i, Cell::Key),
                    words(place, f.text(12.0), 12.0, WHITE, Justify::Center),
                    Node {
                        border: UiRect::all(Val::Px(1.0)),
                        padding: UiRect::axes(Val::Px(4.0), Val::Px(0.0)),
                        ..default()
                    },
                    BorderColor::all(LABEL.with_alpha(0.6)),
                ));
                let mut name = head.spawn((
                    ColumnCell(place, i, Cell::Head),
                    words(place, f.heading(14.0), 14.0, LABEL, Justify::Left),
                ));
                if place != Place::Sight {
                    name.insert(Large);
                }
            });
            c.spawn((
                ColumnCell(place, i, Cell::Big),
                words(place, f.text(BIG[0].1), BIG[0].1, WHITE, Justify::Left),
            ));
            let bar = Vec2::new(width, 6.0);
            c.spawn((
                ColumnCell(place, i, Cell::Bar),
                MaterialNode(mats.add(bar_look(&Gauge::new(0.0, 12, Tone::Cyan)))),
                Node { width: Val::Px(bar.x), height: Val::Px(bar.y), ..default() },
                Sized(place, bar),
            ));
        });
    }
}

/// How large a column's number is by its letters: up to so many, so large (px).
const BIG: [(usize, f32); 4] = [(4, 30.0), (6, 24.0), (9, 18.0), (usize::MAX, 14.0)];

fn big(s: &str) -> f32 {
    let n = s.chars().count();
    BIG.iter().find(|(most, _)| n <= *most).map_or(14.0, |b| b.1)
}

/// The instruments on the dash's screens, each laid out in its region of the cockpit's texture.
pub fn spawn_instruments(commands: &mut Commands, f: &UiFont, mats: &mut Assets<PanelMaterial>) {
    let [tw, th] = TEXTURE.map(|v| v as f32);
    let root =
        Node { position_type: PositionType::Absolute, width: Val::Px(tw), height: Val::Px(th), ..default() };
    commands.spawn((Instruments, root, Visibility::Hidden)).with_children(|p| {
        for s in bc_model::cockpit::build_screens() {
            let place = Place::On(s.show);
            let [x0, y0, x1, y1] = [s.region[0] * tw, s.region[1] * th, s.region[2] * tw, s.region[3] * th];
            // The suit's reads from the dash's end in, the arms' from the middle out to the other end.
            let justify = match s.show {
                Show::Suit => JustifyContent::FlexStart,
                Show::Arms => JustifyContent::FlexEnd,
                _ => JustifyContent::Center,
            };
            p.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(x0 + INSET),
                top: Val::Px(y0 + INSET),
                width: Val::Px(x1 - x0 - 2.0 * INSET),
                height: Val::Px(y1 - y0 - 2.0 * INSET),
                align_items: AlignItems::Center,
                justify_content: justify,
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|p| {
                // Never squeezed into the screen: it's measured as large as it is, to fit it.
                let body = Node { flex_shrink: 0.0, ..row(18.0, AlignItems::Center) };
                p.spawn((ScreenBody(s.show), Gap(place, 16.0), body)).with_children(|p| match s.show {
                    Show::Suit => {
                        silhouette(p, place);
                        p.spawn((Large, stack(0.0))).with_children(|p| {
                            table(p, f, mats, place, List::Hurt, HURT, 48.0, Vec2::ZERO);
                        });
                        table(p, f, mats, place, List::Gauges, GAUGES, 58.0, Vec2::new(104.0, 8.0));
                        p.spawn((Word::Suit, words(place, f.text(12.0), 12.0, LABEL, Justify::Left), Large));
                    }
                    Show::Arms => {
                        p.spawn(Node { align_items: AlignItems::FlexEnd, ..stack(4.0) }).with_children(|p| {
                            p.spawn((Gap(place, 12.0), row(12.0, AlignItems::FlexStart))).with_children(
                                |p| {
                                    columns(p, f, mats, place, 66.0);
                                },
                            );
                            let notes = words(place, f.text(12.0), 12.0, LABEL, Justify::Right);
                            p.spawn((Word::Arms, notes, Large));
                        });
                    }
                    Show::Rail => {
                        p.spawn(Node { align_items: AlignItems::Center, ..stack(2.0) }).with_children(|p| {
                            p.spawn((Gap(place, 12.0), row(12.0, AlignItems::Center)))
                                .with_children(|p| goal(p, f, place));
                            p.spawn((
                                Word::Rail,
                                words(place, f.heading(13.0), 13.0, LABEL, Justify::Center),
                                LetterSpacing::Px(1.0),
                            ));
                        });
                    }
                    Show::Speed | Show::G => {
                        let (n, u) =
                            if s.show == Show::Speed { (Word::Speed, None) } else { (Word::G, Some(())) };
                        p.spawn(Node { align_items: AlignItems::Center, ..stack(0.0) }).with_children(|p| {
                            p.spawn((n, words(place, f.text(30.0), 30.0, WHITE, Justify::Center)));
                            let unit = words(place, f.heading(11.0), 11.0, LABEL, Justify::Center);
                            let mut unit = p.spawn((unit, LetterSpacing::Px(2.0)));
                            match u {
                                Some(()) => unit.insert(Word::GUnit),
                                None => unit.insert(Text::new("M/S")),
                            };
                        });
                    }
                });
            });
        }
    });
}

/// The objective and how far it is, side by side.
pub fn goal(p: &mut ChildSpawnerCommands, f: &UiFont, place: Place) {
    p.spawn((Word::Goal, words(place, f.heading(19.0), 19.0, AMBER, Justify::Left), LetterSpacing::Px(1.5)));
    p.spawn((Word::Far, words(place, f.text(19.0), 19.0, WHITE, Justify::Left)));
}

/// A screen's content, as large as it is: measured to fit it to the screen ([`fit_instruments`]).
#[derive(Component, Clone, Copy)]
pub struct ScreenBody(Show);

/// A screen's margin (px of the texture).
const INSET: f32 = 14.0;

/// Draws the instruments with the camera that paints the cockpit's screens, once it's there.
pub fn place_instruments(
    mut commands: Commands,
    cockpit: Option<Res<crate::cockpit::Cockpit>>,
    roots: Query<Entity, (With<Instruments>, Without<UiTargetCamera>)>,
) {
    let Some(c) = cockpit else { return };
    for root in &roots {
        commands.entity(root).insert(UiTargetCamera(c.screen_camera));
    }
}

/// Sizes everything by its place's scale: a screen's content as large as it fits, measured
/// (`instruments::fit`: in steps, so a word coming and going doesn't make it jitter), the sight's by
/// the view's height; and leaves out in a small view what there's no room for.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn fit_instruments(
    bodies: Query<(&ScreenBody, &ComputedNode)>,
    camera: Query<&Camera, With<MainCamera>>,
    mut scales: ResMut<Scales>,
    mut texts: Query<(Ref<TextSize>, &mut TextFont)>,
    mut boxes: Query<(Option<Ref<Sized>>, Option<Ref<Least>>, &mut Node), Or<(With<Sized>, With<Least>)>>,
    mut gaps: Query<(Ref<Gap>, &mut Node), (Without<Sized>, Without<Least>, Without<Large>)>,
    mut large: Query<&mut Node, (With<Large>, Without<Sized>, Without<Least>)>,
    mut screens: Local<Vec<Screen>>,
    mut last: Local<Option<Scales>>,
) {
    if screens.is_empty() {
        *screens = bc_model::cockpit::build_screens();
    }
    let mut now = *scales;
    if let Some(view) = camera.single().ok().and_then(Camera::logical_viewport_size) {
        // In steps, so a window being dragged doesn't lay the text out every frame.
        now.of[5] = ((view.y / 900.0).clamp(0.6, 1.7) * 20.0).round() / 20.0;
        now.small = view.y < SMALL_VIEW;
    }
    let [tw, th] = TEXTURE.map(|v| v as f32);
    for (b, c) in &bodies {
        let Some(s) = screens.iter().find(|s| s.show == b.0) else { continue };
        let room =
            [(s.region[2] - s.region[0]) * tw - 2.0 * INSET, (s.region[3] - s.region[1]) * th - 2.0 * INSET];
        let size = c.size() * c.inverse_scale_factor();
        let k = &mut now.of[b.0 as usize];
        *k = fit(*k, size.to_array(), room);
    }
    let all = last.is_none_or(|l| l != now);
    if last.is_none_or(|l| l.small != now.small) {
        for mut n in &mut large {
            show_node(&mut n, !now.small);
        }
    }
    *last = Some(now);
    if *scales != now {
        *scales = now;
    }
    for (f, mut font) in &mut texts {
        if all || f.is_changed() {
            let want = FontSize::Px(now.font(f.0, f.1));
            if font.font_size != want {
                font.font_size = want;
            }
        }
    }
    for (g, mut node) in &mut gaps {
        if all || g.is_changed() {
            node.column_gap = Val::Px(g.1 * now.at(g.0));
        }
    }
    for (size, least, mut node) in &mut boxes {
        if let Some(b) = size
            && (all || b.is_changed())
        {
            let k = now.at(b.0);
            if b.1.x > 0.0 {
                node.width = Val::Px(b.1.x * k);
            }
            if b.1.y > 0.0 {
                node.height = Val::Px(b.1.y * k);
            }
        }
        if let Some(m) = least
            && (all || m.is_changed())
        {
            node.min_width = Val::Px(m.1 * now.at(m.0));
        }
    }
}

/// Sets a text's words and colour, only when they change.
pub fn put(text: &mut Mut<Text>, color: &mut Mut<TextColor>, s: &str, c: Color) {
    if text.0 != s {
        text.0.clear();
        text.0.push_str(s);
    }
    if color.0 != c {
        color.0 = c;
    }
}

fn show_node(node: &mut Mut<Node>, on: bool) {
    let want = if on { Display::Flex } else { Display::None };
    if node.display != want {
        node.display = want;
    }
}

/// Draws the readings ([`Readings`]) wherever they're shown.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_instruments(
    readings: Res<Readings>,
    scales: Res<Scales>,
    mut nodes: Query<(Option<&ColumnOf>, Option<&RowOf>, &mut Node), Or<(With<ColumnOf>, With<RowOf>)>>,
    mut cells: Query<
        (Option<&ColumnCell>, Option<&RowCell>, &mut Text, &mut TextColor, &mut TextSize, &mut Node),
        (Or<(With<ColumnCell>, With<RowCell>)>, Without<ColumnOf>, Without<RowOf>, Without<Word>),
    >,
    mut bars: Query<
        (Option<&ColumnCell>, Option<&RowCell>, &MaterialNode<PanelMaterial>, &mut Visibility),
        Without<Text>,
    >,
    mut said: Query<(&Word, &mut Text, &mut TextColor), (Without<ColumnCell>, Without<RowCell>)>,
    mut blocks: Query<(&PartBlock, &mut BackgroundColor, &mut BorderColor)>,
    mut mats: ResMut<Assets<PanelMaterial>>,
    mut looks: Local<bevy::platform::collections::HashMap<AssetId<PanelMaterial>, (u8, u8, Tone)>>,
) {
    let r = &readings.0;
    let (dash, sight): (Vec<Column>, Vec<Column>) = (r.columns(true), r.columns(false));
    let (hurt, gauges): (Vec<Row>, Vec<Row>) = (r.hurt(), r.gauges());
    let column = |p: Place, i: u8| if p == Place::Sight { &sight } else { &dash }.get(usize::from(i));
    let line = |l: List, i: u8| {
        let rows = match l {
            List::Hurt => &hurt,
            List::Gauges => &gauges,
            List::Hold => &r.hold.rows,
        };
        rows.get(usize::from(i))
    };
    for (c, l, mut node) in &mut nodes {
        let on = c.is_some_and(|c| column(c.0, c.1).is_some()) || l.is_some_and(|l| line(l.0, l.1).is_some());
        show_node(&mut node, on);
    }
    for (c, l, mut text, mut color, mut font, mut node) in &mut cells {
        if let Some(cell) = c {
            let Some(col) = column(cell.0, cell.1) else { continue };
            match cell.2 {
                Cell::Key => {
                    put(&mut text, &mut color, col.key, WHITE);
                    show_node(&mut node, !col.key.is_empty());
                }
                Cell::Head => put(&mut text, &mut color, &col.head, tone(col.head_tone)),
                Cell::Big => {
                    put(&mut text, &mut color, &col.big, tone(col.big_tone));
                    let size = big(&col.big);
                    if font.1 != size {
                        font.1 = size;
                    }
                }
                Cell::Bar | Cell::State => {}
            }
        } else if let Some(cell) = l {
            let Some(row) = line(cell.0, cell.1) else { continue };
            match cell.2 {
                Cell::Head => put(&mut text, &mut color, &row.label, tone(row.label_tone)),
                Cell::Big => put(&mut text, &mut color, &row.value, tone(row.value_tone)),
                Cell::State => {
                    put(&mut text, &mut color, &row.state, tone(row.state_tone));
                    show_node(&mut node, !row.state.is_empty() && cell.0 != List::Hurt && !scales.small);
                }
                Cell::Key | Cell::Bar => {}
            }
        }
    }
    // A gauge's look changes only when a segment lights or goes out, or its colour changes.
    for (c, l, mat, mut vis) in &mut bars {
        let gauge = match (c, l) {
            (Some(c), _) => column(c.0, c.1).and_then(|c| c.gauge),
            (_, Some(l)) => line(l.0, l.1).and_then(|r| r.gauge),
            _ => continue,
        };
        // Without a bar its room stays, so the numbers line up.
        vis.set_if_neq(if gauge.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(g) = gauge {
            let key = (g.lit(), g.segments, g.tone);
            if looks.get(&mat.0.id()) != Some(&key) {
                looks.insert(mat.0.id(), key);
                if let Some(mut m) = mats.get_mut(&mat.0) {
                    *m = bar_look(&g);
                }
            }
        }
    }
    let dial = |i: usize| r.flight.dials.get(i);
    let join = |s: [&str; 2], by: &str| s.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(by);
    let notes = join([&r.flight.notes, &r.suit.notes], "\n");
    let arms = join([&r.hold.notes, &r.arms.notes], "   ");
    for (w, mut text, mut color) in &mut said {
        let warned = |t: Tone| if matches!(t, Tone::Amber | Tone::Red) { tone(t) } else { WHITE };
        let number = |i: usize| dial(i).map_or(("", WHITE), |d| (d.number.as_str(), warned(d.gauge.tone)));
        let (s, c) = match w {
            Word::Speed => number(0),
            Word::G => number(1),
            Word::GUnit => dial(1).map_or(("", LABEL), |d| (d.unit.as_str(), tone(d.unit_tone))),
            Word::Suit => (notes.as_str(), tone(r.suit.notes_tone)),
            Word::Arms => {
                (arms.as_str(), tone(if r.hold.notes.is_empty() { Tone::Label } else { Tone::Amber }))
            }
            Word::Hold => (r.hold.notes.as_str(), AMBER),
            Word::Goal => (r.goal.title.as_str(), AMBER),
            Word::Far => (r.goal.far.as_str(), WHITE),
            Word::Rail => match &r.law {
                _ if !r.orrery.is_empty() => (r.orrery.as_str(), ORRERY_PINK),
                Some((s, t)) => (s.as_str(), tone(*t)),
                None => ("", LABEL),
            },
        };
        put(&mut text, &mut color, s, c);
    }
    for (b, mut fill, mut edge) in &mut blocks {
        let f = r.parts[b.0 as usize];
        // Whole, dim; the worse, the brighter; lost, an outline.
        let (c, e) = if f <= 0.0 {
            (Color::NONE, RED.with_alpha(0.8))
        } else if f > 0.99 {
            (LABEL.with_alpha(0.25), LABEL.with_alpha(0.8))
        } else if f >= 0.5 {
            (WHITE.with_alpha(0.45), WHITE)
        } else if f >= 0.25 {
            (AMBER.with_alpha(0.75), AMBER)
        } else {
            (RED.with_alpha(0.75), RED)
        };
        if fill.0 != c {
            fill.0 = c;
        }
        let e = BorderColor::all(e);
        if *edge != e {
            *edge = e;
        }
    }
}
