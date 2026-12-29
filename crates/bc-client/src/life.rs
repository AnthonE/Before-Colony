//! What the town's life is drawn with: the meshes of its people and its cars, made at start-up, and
//! the one material they share. `town.rs` picks who's drawn round the camera and puts its pools of
//! entities on them.
//!
//! - **One material.** What each shows (its paints, its lights, its fade) rides in its `MeshTag`
//!   (`shaders/life.wgsl`), so a pool is a few draws whatever's in it.
//! - **Posed by swapping meshes.** A figure's mesh is its gait's frame for its stride, from a bank
//!   made at start-up (`life_mesh`): no skinning, no vertex shader.

use bc_client_core::life as plan;
use bc_client_core::life_mesh::{self, Body, CUTS, LifeMesh};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};

pub type LifeMaterial = ExtendedMaterial<StandardMaterial, LifeExt>;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct LifeExt {
    #[uniform(100)]
    pub life: LifeParams,
}

/// Set once: nothing in it changes after start-up, so the material never does (a change would
/// re-specialise every entity using it). What changes rides in each entity's `MeshTag`.
#[derive(ShaderType, Clone, Copy, Debug)]
pub struct LifeParams {
    /// rgb: linear base colour; a: perceptual roughness (`bc_client_core::life::PALETTE`).
    pub palette: [Vec4; 64],
}

impl MaterialExtension for LifeExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://bc_client/shaders/life.wgsl".into()
    }

    /// The prepass (WebGPU's ambient occlusion) holds back what the main pass cuts out; WebGL2 has
    /// no prepass, and its shadow passes keep Bevy's own.
    fn prepass_fragment_shader() -> ShaderRef {
        if cfg!(feature = "webgpu") {
            "embedded://bc_client/shaders/life_prepass.wgsl".into()
        } else {
            ShaderRef::Default
        }
    }
}

pub struct LifePlugin;

impl Plugin for LifePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/life_lib.wgsl");
        embedded_asset!(app, "shaders/life.wgsl");
        embedded_asset!(app, "shaders/life_prepass.wgsl");
        app.add_plugins(MaterialPlugin::<LifeMaterial>::default()).add_systems(Startup, setup_life);
    }
}

/// The meshes and the material life is drawn with.
#[derive(Resource)]
pub(crate) struct LifeScene {
    /// The one material all of life is drawn with.
    pub(crate) material: Handle<LifeMaterial>,
    /// Near figures by cut, then the bank's frame (`life_mesh::bank_frame`); far figures by frame.
    pub(crate) near_figures: Vec<Handle<Mesh>>,
    pub(crate) mid_figures: Vec<Handle<Mesh>>,
    /// Vehicles by body: near and mid.
    pub(crate) vehicles: [[Handle<Mesh>; 2]; 4],
    /// Each of those meshes' triangles (they're the render world's once made: their data isn't
    /// kept here).
    pub(crate) tris: std::collections::HashMap<AssetId<Mesh>, u32>,
    /// Keeps the library loaded, so `life.wgsl` can import it.
    _lib: Handle<Shader>,
}

fn to_mesh(m: LifeMesh) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m.colors)
        .with_inserted_indices(Indices::U32(m.indices))
}

fn palette() -> [Vec4; 64] {
    plan::PALETTE.map(|(r, g, b, rough)| {
        let c = Color::srgb(r, g, b).to_linear();
        Vec4::new(c.red, c.green, c.blue, rough)
    })
}

/// Makes the meshes and the material.
fn setup_life(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<LifeMaterial>>,
    assets: Res<AssetServer>,
) {
    let material = materials.add(ExtendedMaterial {
        base: StandardMaterial { perceptual_roughness: 0.5, ..default() },
        extension: LifeExt { life: LifeParams { palette: palette() } },
    });
    let mut tris = std::collections::HashMap::new();
    let mut add = |m: LifeMesh| {
        let n = (m.indices.len() / 3) as u32;
        let h = meshes.add(to_mesh(m));
        tris.insert(h.id(), n);
        h
    };
    let mut near_figures = Vec::new();
    for cut in 0..CUTS {
        for (g, u) in life_mesh::bank(true) {
            near_figures.push(add(life_mesh::civilian_mesh(cut, g, u)));
        }
    }
    let mid_figures =
        life_mesh::bank(false).into_iter().map(|(g, u)| add(life_mesh::mid_figure(g, u))).collect();
    let vehicles = Body::ALL.map(|b| [true, false].map(|near| add(life_mesh::vehicle_mesh(b, near))));
    commands.insert_resource(LifeScene {
        material,
        near_figures,
        mid_figures,
        vehicles,
        tris,
        _lib: assets.load("embedded://bc_client/shaders/life_lib.wgsl"),
    });
}
