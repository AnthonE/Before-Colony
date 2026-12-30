//! Every frame's suit meshes, baked once at startup from `bc_model`'s designs: one mesh per bone,
//! per frame, per level of detail, all drawn with the shared hull material.

use std::collections::HashMap;

use bc_model::kit::MeshData;
use bc_model::rig::BONES;
use bc_model::{LODS, Lod, Sockets};
use bc_proto::FrameId;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// One frame at one level of detail: a mesh per bone, in `Bone` order (None where the bone has
/// nothing).
pub struct FrameModel {
    pub bones: [Option<Handle<Mesh>>; BONES],
}

/// Every frame's meshes and sockets.
#[derive(Resource)]
pub struct SuitMeshLib {
    models: HashMap<(FrameId, Lod), FrameModel>,
    sockets: HashMap<FrameId, Sockets>,
    /// The bones the cockpit view leaves out (`bc_model::near_eye_bones`), by frame.
    near_eye: HashMap<FrameId, u32>,
    /// Where the Pill goes, by frame (`bc_model::shoulder_decal`), and a worn decal on the right
    /// shoulder (`bc_model::shoulder_decal_right`).
    decals: HashMap<FrameId, bc_model::Decal>,
    decals_right: HashMap<FrameId, bc_model::Decal>,
    /// One of a Corona's wards as it flies out of its rack (`bc_model::ward_disc`).
    pub ward_disc: Handle<Mesh>,
}

impl SuitMeshLib {
    pub fn model(&self, frame: FrameId, lod: Lod) -> &FrameModel {
        &self.models[&(frame, lod)]
    }

    pub fn sockets(&self, frame: FrameId) -> &Sockets {
        &self.sockets[&frame]
    }

    /// Where a decal goes on `frame`'s shoulder.
    pub fn decal(&self, frame: FrameId) -> Option<bc_model::Decal> {
        self.decals.get(&frame).copied()
    }

    /// Where a worn decal goes on `frame`'s right shoulder.
    pub fn decal_right(&self, frame: FrameId) -> Option<bc_model::Decal> {
        self.decals_right.get(&frame).copied()
    }

    /// The bones of `frame` the cockpit view leaves out (bit `Bone::index`).
    pub fn near_eye(&self, frame: FrameId) -> u32 {
        self.near_eye.get(&frame).copied().unwrap_or(0)
    }
}

pub fn mesh(m: MeshData) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m.colors)
        .with_inserted_indices(Indices::U32(m.indices))
}

/// Builds every frame's meshes (a few milliseconds).
pub fn build_suit_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut models = HashMap::new();
    let mut sockets = HashMap::new();
    let mut near_eye = HashMap::new();
    let mut decals = HashMap::new();
    let mut decals_right = HashMap::new();
    // The First Argo, posed while there's no frame to hold up.
    let argo = LODS.map(|lod| bc_model::build(FrameId::Argo, lod));
    bc_client_core::square_mesh::pose_first_argo(&argo[0], &argo[1]);
    for frame in FrameId::ALL {
        for lod in LODS {
            let model = bc_model::build(frame, lod);
            if lod == Lod::Near {
                near_eye.insert(frame, bc_model::near_eye_bones(&model, bc_model::NEAR_EYE));
                if let Some(d) = bc_model::shoulder_decal(&model) {
                    decals.insert(frame, d);
                }
                if let Some(d) = bc_model::shoulder_decal_right(&model) {
                    decals_right.insert(frame, d);
                }
            }
            let mut bones: [Option<Handle<Mesh>>; BONES] = std::array::from_fn(|_| None);
            for (slot, m) in bones.iter_mut().zip(model.bones) {
                *slot = m.map(|m| meshes.add(mesh(m)));
            }
            models.insert((frame, lod), FrameModel { bones });
            if lod == Lod::Near {
                sockets.insert(frame, model.sockets);
            }
        }
    }
    let ward_disc = meshes.add(mesh(bc_model::ward_disc(Lod::Near)));
    commands.insert_resource(SuitMeshLib { models, sockets, near_eye, decals, decals_right, ward_disc });
}
