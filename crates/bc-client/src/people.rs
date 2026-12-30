//! The other pilots on foot in the town and on the base's deck, drawn: a figure in a flight suit of
//! each pilot's own colour (`bc_client_core::figure`, `plaza::suit_colour`), striding as fast as they
//! move, and their name over them when they're near; driving, their car in their colour. Who's where
//! is the [`Crowd`]: the plaza's people in game mode (`fill_crowd`), or a showcase's.

use std::collections::HashMap;

use bc_client_core::figure::{self, Paint, Piece};
use bc_client_core::plaza::suit_colour;
use bc_proto::presence::{BASE_DECK, PersonPose};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::camera::MainCamera;
use crate::hud::UiFont;
use crate::town::TOWN_LAYER;

/// Names show within this distance, m.
const NAME_REACH: f32 = 40.0;

/// The people to draw: slot, name and pose.
#[derive(Resource, Default)]
pub struct Crowd(pub Vec<(u16, String, PersonPose)>);

/// Where each person drawn has their head this frame, in the render's frame (the camera's), by
/// slot: where their voice comes from (`voice.rs`).
#[derive(Resource, Default)]
pub struct Heads(pub HashMap<u16, Vec3>);

pub struct PeoplePlugin;

impl Plugin for PeoplePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Crowd>()
            .init_resource::<Heads>()
            .add_systems(Startup, setup_people)
            .add_systems(Update, draw_people.in_set(crate::view::Vis::Suits))
            .add_systems(Update, name_tags.in_set(crate::view::Vis::Hud));
    }
}

/// The figure's meshes (a piece's paints apart) and its trim's and visor's materials; a car's
/// (body, glass, tyres).
#[derive(Resource)]
struct PeopleScene {
    meshes: Vec<(usize, Paint, Handle<Mesh>)>,
    trim: Handle<StandardMaterial>,
    visor: Handle<StandardMaterial>,
    car: [Handle<Mesh>; 3],
    glass: Handle<StandardMaterial>,
    tyre: Handle<StandardMaterial>,
}

/// Boxes `(centre, half extents)` as one mesh, faces out.
fn boxes(parts: &[(Vec3, Vec3)]) -> Mesh {
    let (mut pos, mut nrm, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for (c, h) in parts {
        for (n, u, v) in [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (-Vec3::X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (-Vec3::Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (-Vec3::Z, Vec3::Y, Vec3::X),
        ] {
            let base = pos.len() as u32;
            let f = *c + n * *h;
            let (du, dv) = (u * *h, v * *h);
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pos.push((f + du * a + dv * b).to_array());
                nrm.push(n.to_array());
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_indices(Indices::U32(idx))
}

/// A car (facing +z, wheels on the ground): its body, its glass, its tyres.
fn car_meshes() -> [Mesh; 3] {
    let sp = bc_sim::car::CAR;
    let (hl, hw) = (0.5 * sp.length, 0.5 * sp.width);
    let body = [
        (Vec3::new(0.0, 0.62, 0.0), Vec3::new(hw, 0.33, hl)),
        (Vec3::new(0.0, sp.height - 0.04, -0.2), Vec3::new(hw - 0.12, 0.04, 1.05)),
    ];
    let glass = [(Vec3::new(0.0, 1.17, -0.2), Vec3::new(hw - 0.1, 0.22, 1.15))];
    let wheel = |x: f32, z: f32| (Vec3::new(x, 0.32, z), Vec3::new(0.12, 0.32, 0.32));
    let tyres =
        [wheel(-hw + 0.1, 1.35), wheel(hw - 0.1, 1.35), wheel(-hw + 0.1, -1.35), wheel(hw - 0.1, -1.35)];
    [boxes(&body), boxes(&glass), boxes(&tyres)]
}

/// A pilot drawn: their slot, their stride, where they were last frame (to stride by it), their
/// pieces' joints, their name tag, and the car they might drive.
#[derive(Component)]
struct Figure {
    id: u16,
    /// The floor they were drawn on (`PersonPose::floor`): the town's figures are on its render
    /// layer, the base's deck's on the world's.
    floor: u8,
    /// Their callsign, as the radio names them.
    name: String,
    phase: f32,
    last: Option<(f32, f32, f32)>,
    joints: [Entity; 12],
    tag: Entity,
    car: Entity,
}

fn setup_people(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut out = Vec::new();
    for (i, piece) in Piece::ALL.iter().enumerate() {
        let m = figure::mesh(*piece);
        for paint in [Paint::Suit, Paint::Trim, Paint::Visor] {
            // This paint's triangles alone.
            let mut map: HashMap<u32, u32> = HashMap::new();
            let (mut pos, mut nrm, mut idx) = (Vec::new(), Vec::new(), Vec::new());
            for tri in m.indices.chunks(3) {
                if tri.iter().any(|v| m.paint[*v as usize] != paint) {
                    continue;
                }
                for v in tri {
                    let k = *map.entry(*v).or_insert_with(|| {
                        pos.push(m.positions[*v as usize]);
                        nrm.push(m.normals[*v as usize]);
                        pos.len() as u32 - 1
                    });
                    idx.push(k);
                }
            }
            if idx.is_empty() {
                continue;
            }
            let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
                .with_inserted_indices(Indices::U32(idx));
            out.push((i, paint, meshes.add(mesh)));
        }
    }
    let trim = materials.add(StandardMaterial {
        base_color: Color::srgb(0.86, 0.87, 0.85),
        perceptual_roughness: 0.55,
        ..default()
    });
    let visor = materials.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.04, 0.05),
        perceptual_roughness: 0.08,
        metallic: 0.6,
        ..default()
    });
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgba(0.12, 0.18, 0.22, 0.4),
        perceptual_roughness: 0.05,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let tyre = materials.add(StandardMaterial {
        base_color: Color::srgb(0.04, 0.04, 0.045),
        perceptual_roughness: 0.9,
        ..default()
    });
    let car = car_meshes().map(|m| meshes.add(m));
    commands.insert_resource(PeopleScene { meshes: out, trim, visor, car, glass, tyre });
}

/// Builds a figure for `id`, named `name`, on floor `floor` (the base's deck's on the world's render
/// layer; the town's on its own).
fn spawn_figure(
    commands: &mut Commands,
    scene: &PeopleScene,
    materials: &mut Assets<StandardMaterial>,
    font: &UiFont,
    (id, floor): (u16, u8),
    name: &str,
) -> Entity {
    let [r, g, b] = suit_colour(name);
    let suit = materials.add(StandardMaterial {
        base_color: Color::srgb(r, g, b),
        perceptual_roughness: 0.7,
        ..default()
    });
    // Their car's paint: their colour, glossy, seen from inside too.
    let paint = materials.add(StandardMaterial {
        base_color: Color::srgb(r, g, b),
        perceptual_roughness: 0.25,
        metallic: 0.3,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let layer = RenderLayers::layer(if floor == BASE_DECK { 0 } else { TOWN_LAYER });
    let root = commands.spawn((Transform::default(), Visibility::default(), layer.clone())).id();
    let mut joints = [root; 12];
    for (i, piece) in Piece::ALL.iter().enumerate() {
        let parent =
            piece.parent().map_or(root, |p| joints[Piece::ALL.iter().position(|x| *x == p).unwrap()]);
        joints[i] = commands
            .spawn((
                Transform::from_translation(piece.joint()),
                Visibility::default(),
                layer.clone(),
                ChildOf(parent),
            ))
            .id();
    }
    for (i, paint, mesh) in &scene.meshes {
        let material = match paint {
            Paint::Suit => suit.clone(),
            Paint::Trim => scene.trim.clone(),
            Paint::Visor => scene.visor.clone(),
        };
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            Transform::default(),
            layer.clone(),
            ChildOf(joints[*i]),
        ));
    }
    let car = commands.spawn((Transform::default(), Visibility::Hidden, layer.clone(), ChildOf(root))).id();
    for (mesh, material) in scene.car.iter().zip([&paint, &scene.glass, &scene.tyre]) {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            layer.clone(),
            ChildOf(car),
        ));
    }
    let tag = commands
        .spawn((
            Text::new(name.to_string()),
            font.heading(13.0),
            TextColor(Color::srgb(0.5 + 0.5 * r, 0.5 + 0.5 * g, 0.5 + 0.5 * b)),
            TextShadow::default(),
            Node { position_type: PositionType::Absolute, ..default() },
            Visibility::Hidden,
        ))
        .id();
    commands.entity(root).insert(Figure {
        id,
        floor,
        name: name.to_string(),
        phase: 0.0,
        last: None,
        joints,
        tag,
        car,
    });
    root
}

/// Keeps a figure for everyone in the crowd, where they are, striding as they move.
#[allow(clippy::too_many_arguments)]
fn draw_people(
    mut commands: Commands,
    crowd: Res<Crowd>,
    (base, town, town_at): (Res<crate::base::BaseView>, Res<crate::town::TownView>, Res<crate::town::TownAt>),
    scene: Option<Res<PeopleScene>>,
    font: Res<UiFont>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut figures: Query<(Entity, &mut Figure, &mut Transform)>,
    mut joints: Query<(&mut Transform, &mut Visibility), Without<Figure>>,
) {
    let Some(scene) = scene else { return };
    let want: HashMap<u16, (&str, &PersonPose)> = if base.active || town.active {
        crowd.0.iter().map(|(id, n, p)| (*id, (n.as_str(), p))).collect()
    } else {
        HashMap::new()
    };
    let mut have = Vec::new();
    for (e, mut f, mut tf) in &mut figures {
        // Gone, or on another floor than their figure's (it's built again there).
        let Some((_, pose)) = want.get(&f.id).filter(|(_, p)| p.floor == f.floor) else {
            commands.entity(f.tag).despawn();
            commands.entity(e).despawn();
            continue;
        };
        have.push(f.id);
        // Knocked down (the server's word), they lie on their back where they fell.
        let lying = pose.down();
        let fallen = if lying { Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
        let turned = Quat::from_rotation_y(pose.yaw) * fallen;
        let laid = PersonPose { h: pose.h + figure::LIE_UP, ..**pose };
        let pose: &PersonPose = if lying { &laid } else { pose };
        // On the base's deck or in the town, drawn round the view as the floor is.
        (tf.translation, tf.rotation) = if pose.floor == BASE_DECK {
            crate::base::place_pose(pose, turned, base.s)
        } else {
            crate::town::place_pose(pose, turned, &town_at)
        };
        // Stride by how far they went.
        if let Some((x, s, _)) = f.last {
            let ds = if pose.floor == BASE_DECK {
                pose.s - s
            } else {
                bc_sim::colony::deck::round_from(bc_sim::colony::deck::RING, s, pose.s)
            };
            let d = (pose.x - x).hypot(ds).min(2.0);
            f.phase = (f.phase + figure::stride_phase(d, pose.running)) % std::f32::consts::TAU;
        }
        f.last = Some((pose.x, pose.s, pose.h));
        // Driving, they're out of sight in their car.
        let in_car = pose.driving();
        let turns = if lying {
            figure::lying()
        } else {
            let standing = figure::pose(f.phase, pose.speed, pose.pitch, pose.grounded, pose.running);
            // Throwing a blow, as their pose says while its swing plays.
            if pose.striking() { figure::strike(standing) } else { standing }
        };
        for (i, j) in f.joints.iter().enumerate() {
            if let Ok((mut t, _)) = joints.get_mut(*j) {
                t.rotation = turns[i];
            }
        }
        show(&mut joints, f.joints[0], !in_car);
        show(&mut joints, f.car, in_car);
    }
    for (id, (name, pose)) in &want {
        if !have.contains(id) {
            spawn_figure(&mut commands, &scene, &mut materials, &font, (*id, pose.floor), name);
        }
    }
}

/// Shows or hides a part of a figure (or their car).
fn show(parts: &mut Query<(&mut Transform, &mut Visibility), Without<Figure>>, e: Entity, on: bool) {
    if let Ok((_, mut vis)) = parts.get_mut(e) {
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

/// How long a line said on the radio stays over its speaker's head, s.
const SAID_SECS: f64 = 8.0;

/// Names over the near ones, and over each, what they last said on the radio (for a while; a
/// showcase has no radio).
fn name_tags(
    figures: Query<(&Figure, &Transform)>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut tags: Query<(&mut Node, &mut Visibility, &mut Text)>,
    spoken: Option<Res<crate::chat::Spoken>>,
    mut heads: ResMut<Heads>,
) {
    heads.0.clear();
    let Ok((cam, cam_tf)) = cams.single() else { return };
    let now = crate::net::now_s();
    for (f, tf) in &figures {
        let Ok((mut node, mut vis, mut text)) = tags.get_mut(f.tag) else { continue };
        let said = spoken.as_ref().and_then(|s| s.0.get(&f.name)).filter(|(_, at)| now - at < SAID_SECS);
        let want = match said {
            Some((line, _)) => format!("{}\n{line}", f.name),
            None => f.name.clone(),
        };
        if text.0 != want {
            text.0 = want;
        }
        let head = tf.translation + tf.rotation * Vec3::Y * 2.05;
        heads.0.insert(f.id, head - tf.rotation * Vec3::Y * 0.45);
        let near = cam_tf.translation().distance(head) < NAME_REACH;
        let shown = near.then(|| cam.world_to_viewport(cam_tf, head).ok()).flatten();
        match shown {
            Some(p) => {
                node.left = Val::Px(p.x - 40.0);
                node.top = Val::Px(p.y - 18.0);
                if *vis != Visibility::Visible {
                    *vis = Visibility::Visible;
                }
            }
            None => {
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
            }
        }
    }
}

/// Game mode: the people near the pilot, from the plaza (none in the bay or in space), and the
/// colony's clock for the town's life. (The pilot's own car keeps the look it had at the kerb:
/// `town::draw_life` draws it.)
pub fn fill_crowd(
    game: NonSend<crate::net::GameClient>,
    mut crowd: ResMut<Crowd>,
    mut clock: ResMut<crate::town::TownClock>,
) {
    let g = game.borrow();
    let now = crate::net::now_s();
    let (tick, frac) = g.core.colony_tick(now);
    *clock = crate::town::TownClock(tick, frac);
    let people: Vec<(u16, String, PersonPose)> = if g.core.hangar.in_base() || g.core.hangar.in_town() {
        g.core.people(now).into_iter().map(|(id, name, p)| (id, name.to_string(), p)).collect()
    } else {
        Vec::new()
    };
    if crowd.0 != people {
        crowd.0 = people;
    }
}
