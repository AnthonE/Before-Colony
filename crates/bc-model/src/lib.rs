//! Procedural suits as plain mesh data: a modelling kit (`kit`), one skeleton for every
//! frame (`rig`) and each frame's design (`frames`). The client bakes each frame into one mesh per
//! bone, per level of detail, and builds a suit as a tree of bone entities, so it can be posed and
//! broken apart. Each vertex carries its ambient occlusion, baked from the whole suit at rest (`ao`).
//!
//! Since every frame stands on the same skeleton, a suit can also be put together from several:
//! one frame's head on another's body, a third's arms or legs ([`Parts`], [`build_parts`]).
//!
//! How a suit holds its gun is [`hold`]'s: the client poses it so, and every frame's gun is built to
//! clear the suit that holds it.

mod algol;
mod altair;
mod antares;
mod ao;
mod aquila;
mod argo;
mod canopus;
mod cetus;
pub mod cockpit;
mod corvus;
pub mod decal;
mod detail;
pub mod frames;
pub mod hold;
pub mod ik;
pub mod kit;
pub mod paint;
mod prototypes;
pub mod rig;
mod thuban;

use bc_proto::FrameId;
use glam::{Affine3A, Vec2, Vec3};

use kit::{Builder, Hoop, MeshData, Paint};
use rig::{BONES, Bone};

/// How much detail a suit is built with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lod {
    /// Bevels, greebles, and round parts in full segments.
    Near,
    /// A few hundred metres off: no bevels or greebles, half the segments.
    Far,
}

pub const LODS: [Lod; 2] = [Lod::Near, Lod::Far];

/// A chamfer at least this big (m) rounds a piece's shape rather than catching the light, so it
/// stays at [`Lod::Far`].
const SHAPING_CHAMFER: f32 = 0.32;

/// Where things attach to a frame, in their bone's space (a [`Model`]'s; the designs' own space while
/// one is being drawn, as every shape's is). Directions are unit vectors; what a
/// frame's kit lacks stays at its default (None, or empty).
#[derive(Clone, Debug, Default)]
pub struct Sockets {
    /// The main weapon's muzzle, on [`Bone::Weapon`].
    pub muzzle: Vec3,
    /// Main thruster nozzles on [`Bone::Backpack`]: position and exhaust direction.
    pub nozzles: Vec<(Vec3, Vec3)>,
    /// The beam saber's hilt on [`Bone::HandL`], and the blade's direction.
    pub saber: (Vec3, Vec3),
    /// A blade in the left hand, on [`Bone::HandL`]: where it starts (the top of its hilt, or a
    /// polearm's emitter) and the way it points. Antares' combat knife, Canopus's left heat
    /// blade, Thuban's beam glaive.
    pub blade_left: Option<(Vec3, Vec3)>,
    /// A blade in the right hand, on [`Bone::Weapon`]: where it starts (the top of its hilt, or
    /// the beam emitter) and the way it points. Algol's beam scythe, Canopus's right heat
    /// blade.
    pub blade_right: Option<(Vec3, Vec3)>,
    /// Thuban's Talon, on [`Bone::HandR`]: the tip of the dragon head's snout and the way
    /// it faces (where the head flies out on its cable).
    pub talon: Option<(Vec3, Vec3)>,
    /// The flamethrower's nozzle in the dragon's mouth, on [`Bone::HandR`], and the way it fires.
    pub flame: Option<(Vec3, Vec3)>,
    /// Missile launch points (the pods' hatches), each on the bone it rides: shoulder pods, leg
    /// pods.
    pub missiles: Vec<(Bone, Vec3)>,
    /// The cockpit view's eye, on [`Bone::Head`]: the head's main camera, whose picture is what the
    /// cockpit's monitors show (Aquila's looks out over its nose from the canopy).
    pub eye: Vec3,
    /// The eye is inside the head, so the cockpit view doesn't draw the head.
    pub eye_in_head: bool,
    /// A power cable from the backpack to the main weapon (the Sagittarius's, from its generator
    /// to its cannon): where it leaves [`Bone::Backpack`] and where it plugs into [`Bone::Weapon`].
    /// The client draws it between them as they're posed.
    pub cable: Option<(Vec3, Vec3)>,
    /// Wards racked on [`Bone::Props`] (the Corona's), each one's centre and the way its face
    /// looks: where the client's flying ones ([`ward_disc`]) leave from and come home to.
    pub wards: Vec<(Vec3, Vec3)>,
    /// The verniers in the soles: each one's bone (a foot, or its toes), its throat there and the
    /// way it fires (down out of the sole), lit as the suit thrusts up.
    pub soles: Vec<(Bone, Vec3, Vec3)>,
}

impl Sockets {
    /// From the designs' space into the suit's frame ([`rig::mirror`]).
    fn mirrored(self) -> Self {
        let m = rig::mirror;
        let two = |(p, d): (Vec3, Vec3)| (m(p), m(d));
        Self {
            muzzle: m(self.muzzle),
            nozzles: self.nozzles.into_iter().map(two).collect(),
            saber: two(self.saber),
            blade_left: self.blade_left.map(two),
            blade_right: self.blade_right.map(two),
            talon: self.talon.map(two),
            flame: self.flame.map(two),
            missiles: self.missiles.into_iter().map(|(b, p)| (b, m(p))).collect(),
            eye: m(self.eye),
            eye_in_head: self.eye_in_head,
            cable: self.cable.map(two),
            wards: self.wards.into_iter().map(two).collect(),
            soles: self.soles.into_iter().map(|(b, p, d)| (b, m(p), m(d))).collect(),
        }
    }
}

/// Where a humanoid head's main camera sits, in the suit's frame at rest: between the eyes, at
/// the face.
const HEAD_EYE: Vec3 = Vec3::new(0.0, 6.75, 1.1);

/// Where a humanoid head's helmet starts above its collar, in the suit's frame at rest.
const HEAD_BASE: f32 = 6.1;

/// One frame at one level of detail.
#[derive(Clone, Debug)]
pub struct Model {
    /// A mesh per bone, in [`Bone`] order (None where the bone has nothing).
    pub bones: Vec<Option<MeshData>>,
    pub sockets: Sockets,
}

impl Model {
    pub fn triangles(&self) -> usize {
        self.bones.iter().flatten().map(|m| m.indices.len() / 3).sum()
    }
}

/// Builds `frame` at `lod`.
pub fn build(frame: FrameId, lod: Lod) -> Model {
    build_parts(Parts::whole(frame), lod)
}

/// Where a decal sits on a suit: on a bone, in its mesh's space, on the armour's outer face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decal {
    pub bone: Bone,
    /// The decal's centre, a hair off the surface.
    pub pos: Vec3,
    /// The way it faces.
    pub normal: Vec3,
    /// Its side (m).
    pub size: f32,
}

/// The left shoulder's outer face, whatever the frame's armour there looks like: read off the mesh
/// by shooting a ray in from outside (some shoulders are wedges, some are hoops, some carry a block).
pub fn shoulder_decal(m: &Model) -> Option<Decal> {
    [Bone::ShoulderL, Bone::UpperArmL]
        .into_iter()
        .find_map(|bone| outer_face(bone, m.bones[bone.index()].as_ref()?, 1.0))
}

/// The right shoulder's outer face, as [`shoulder_decal`] finds the left's: where a worn decal
/// goes (the Pill has the left).
pub fn shoulder_decal_right(m: &Model) -> Option<Decal> {
    [Bone::ShoulderR, Bone::UpperArmR]
        .into_iter()
        .find_map(|bone| outer_face(bone, m.bones[bone.index()].as_ref()?, -1.0))
}

/// The face met first coming in from `dir` (1: the suit's left, at +x; −1: its right).
fn outer_face(bone: Bone, mesh: &MeshData, dir: f32) -> Option<Decal> {
    let at = |k: u32| Vec3::from(mesh.positions[k as usize]);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &mesh.positions {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    let (dy, dz) = (hi.y - lo.y, hi.z - lo.z);
    if dy <= 0.0 || dz <= 0.0 {
        return None;
    }
    // The first face met coming in from that side (along -x for the suit's left, at +x) at a
    // point of the shoulder's side: its middle if there's anything there, else a little off it.
    let spots = [(0.5, 0.5), (0.5, 0.35), (0.5, 0.65), (0.35, 0.5), (0.65, 0.5), (0.3, 0.3), (0.7, 0.7)];
    spots.into_iter().find_map(|(fy, fz)| {
        let (y, z) = (lo.y + dy * fy, lo.z + dz * fz);
        let mut best: Option<(f32, Vec3)> = None;
        for tri in mesh.indices.as_chunks::<3>().0 {
            let (a, b, c) = (at(tri[0]), at(tri[1]), at(tri[2]));
            let n = (b - a).cross(c - a);
            // Facing out, and steep enough to read as a side.
            if n.length_squared() < 1e-10 || n.normalize().x * dir < 0.5 {
                continue;
            }
            // Where the ray meets its plane, and whether that's inside it (in y, z).
            let x = a.x - (n.y * (y - a.y) + n.z * (z - a.z)) / n.x;
            let side = |p: Vec3, q: Vec3| (q.y - p.y) * (z - p.z) - (q.z - p.z) * (y - p.y);
            let (s0, s1, s2) = (side(a, b), side(b, c), side(c, a));
            let inside = (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0) || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0);
            if inside && best.is_none_or(|(bx, _)| x * dir > bx * dir) {
                best = Some((x, n.normalize()));
            }
        }
        best.map(|(x, normal)| Decal {
            bone,
            pos: Vec3::new(x, y, z) + normal * 0.02,
            normal,
            size: (dy.min(dz) * 0.55).clamp(0.3, 1.6),
        })
    })
}

/// A section of a suit: the bones a part swap takes from one frame together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Head,
    /// The torso, chest and waist (and what's built into them: Altair's shoulder cannons).
    Body,
    /// Shoulders, arms and hands, with what rides them: a shield, the Argo's 105 mm rifle, the
    /// beam saber's hilt, Thuban's Talon.
    Arms,
    Legs,
    /// The backpack and its wings, and anything floating free round the suit (the Cetus's
    /// shield pods).
    Backpack,
    /// The main weapon in the right hand.
    Weapon,
}

impl Section {
    pub const ALL: [Section; 6] =
        [Section::Head, Section::Body, Section::Arms, Section::Legs, Section::Backpack, Section::Weapon];

    /// The section `bone` belongs to.
    pub fn of(bone: Bone) -> Section {
        use Bone::*;
        match bone {
            Head => Section::Head,
            Torso | Chest | Waist => Section::Body,
            ShoulderL | UpperArmL | ForearmL | HandL | ShoulderR | UpperArmR | ForearmR | HandR | Shield => {
                Section::Arms
            }
            ThighL | ShinL | FootL | ToeL | ThighR | ShinR | FootR | ToeR => Section::Legs,
            Backpack | WingL | WingR | Props => Section::Backpack,
            Weapon => Section::Weapon,
        }
    }
}

/// Which frame's design each section of a suit is drawn from. Every frame stands on the one
/// skeleton, so a head, a pair of arms or of legs from one fits any other's body; their sockets
/// come with them (the eye with the head, the saber and the fang with the arms, the nozzles with
/// the backpack, the muzzle with the weapon, each missile hatch with the bone it's on).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Parts {
    pub head: FrameId,
    pub body: FrameId,
    pub arms: FrameId,
    pub legs: FrameId,
    pub backpack: FrameId,
    pub weapon: FrameId,
}

impl Parts {
    /// A frame as it was designed: every section its own.
    pub const fn whole(frame: FrameId) -> Self {
        Self { head: frame, body: frame, arms: frame, legs: frame, backpack: frame, weapon: frame }
    }

    /// The same, with `section` from `frame`.
    pub fn with(mut self, section: Section, frame: FrameId) -> Self {
        *self.slot(section) = frame;
        self
    }

    /// The frame `section` is drawn from.
    pub fn frame(mut self, section: Section) -> FrameId {
        *self.slot(section)
    }

    /// The frame `bone` is drawn from.
    pub fn of(self, bone: Bone) -> FrameId {
        self.frame(Section::of(bone))
    }

    fn slot(&mut self, section: Section) -> &mut FrameId {
        match section {
            Section::Head => &mut self.head,
            Section::Body => &mut self.body,
            Section::Arms => &mut self.arms,
            Section::Legs => &mut self.legs,
            Section::Backpack => &mut self.backpack,
            Section::Weapon => &mut self.weapon,
        }
    }
}

/// Builds a suit from `parts` at `lod`: each section's bones and sockets from its frame's design,
/// the occlusion baked over the suit they make together.
pub fn build_parts(parts: Parts, lod: Lod) -> Model {
    // Each frame the parts come from, designed once.
    let mut designs: Vec<(FrameId, Designer)> = Vec::new();
    for section in Section::ALL {
        let frame = parts.frame(section);
        if !designs.iter().any(|(f, _)| *f == frame) {
            let mut d = Designer::new(lod);
            frames::design(frame, &mut d);
            designs.push((frame, d));
        }
    }
    let frames: Vec<FrameId> = designs.iter().map(|(f, _)| *f).collect();
    let from = |frame: FrameId| frames.iter().position(|f| *f == frame).unwrap_or(0);
    let mut bones: Vec<_> = rig::ALL
        .iter()
        .map(|&b| std::mem::take(&mut designs[from(parts.of(b))].1.bones[b.index()]))
        .collect();
    // Another frame's head is set where this body's own sat.
    let lift = Vec3::Y * (designs[from(parts.body)].1.head_base - designs[from(parts.head)].1.head_base);
    bones[Bone::Head.index()].translate(lift);
    let sockets_of = |section: Section| &designs[from(parts.frame(section))].1.sockets;
    let (head, arms, weapon) =
        (sockets_of(Section::Head), sockets_of(Section::Arms), sockets_of(Section::Weapon));
    let sockets = Sockets {
        muzzle: weapon.muzzle,
        nozzles: sockets_of(Section::Backpack).nozzles.clone(),
        saber: arms.saber,
        blade_left: arms.blade_left,
        blade_right: weapon.blade_right,
        talon: arms.talon,
        flame: arms.flame,
        // Each hatch with the bone it's on.
        missiles: designs
            .iter()
            .flat_map(|(f, d)| d.sockets.missiles.iter().filter(move |(b, _)| parts.of(*b) == *f))
            .copied()
            .collect(),
        eye: head.eye + lift,
        eye_in_head: head.eye_in_head,
        // A cable runs only between its own frame's backpack and weapon.
        cable: weapon.cable.filter(|_| parts.backpack == parts.weapon),
        wards: sockets_of(Section::Backpack).wards.clone(),
        soles: sockets_of(Section::Legs).soles.clone(),
    };
    let joints: Vec<Vec3> = rig::ALL.iter().map(|b| frames::j(*b)).collect();
    ao::bake(&mut bones, &joints);
    // Out of the designs' space, into the suit's own frame.
    let bones = bones.into_iter().map(|b| (!b.is_empty()).then(|| b.mirrored().finish())).collect();
    Model { bones, sockets: sockets.mirrored() }
}

/// One ward disc as the client flies it out of its rack (`Sockets::wards`): centred on its own
/// origin, its face looking along +z, its tab down (-y). Its occlusion is its own.
pub fn ward_disc(lod: Lod) -> MeshData {
    let mut d = Designer::new(lod);
    prototypes::ward_disc_shape(&mut d.on(Bone::Torso), Affine3A::IDENTITY);
    let mut b = std::mem::take(&mut d.bones[Bone::Torso.index()]);
    ao::bake(std::slice::from_mut(&mut b), &[Vec3::ZERO]);
    b.mirrored().finish()
}

/// Builds one frame: shapes are given on the suit at rest in the designs' space (x right, y up, z
/// forward) and land in their bone's own.
pub struct Designer {
    bones: Vec<Builder>,
    pub lod: Lod,
    pub sockets: Sockets,
    /// Where the head's helmet starts (the foot of what shows above the collar): a head swapped
    /// in from another frame is set there, so it sits on this body as this frame's own head did.
    /// The Argo's head sinks into its chest, the others' stand on a neck.
    pub head_base: f32,
}

impl Designer {
    fn new(lod: Lod) -> Self {
        let sockets =
            Sockets { eye: Self::local(Bone::Head, HEAD_EYE), eye_in_head: true, ..Sockets::default() };
        Self { bones: (0..BONES).map(|_| Builder::default()).collect(), lod, sockets, head_base: HEAD_BASE }
    }

    /// Shapes on `bone`.
    pub fn on(&mut self, bone: Bone) -> On<'_> {
        let to_bone = Affine3A::from_translation(-frames::j(bone));
        On { b: &mut self.bones[bone.index()], to_bone, lod: self.lod }
    }

    pub fn near(&self) -> bool {
        self.lod == Lod::Near
    }

    /// A point on the suit at rest, in `bone`'s space (for sockets).
    pub fn local(bone: Bone, p: Vec3) -> Vec3 {
        p - frames::j(bone)
    }
}

/// Shapes going onto one bone.
pub struct On<'a> {
    b: &'a mut Builder,
    to_bone: Affine3A,
    lod: Lod,
}

impl On<'_> {
    /// Panel seed for what follows (0..1).
    pub fn seed(&mut self, s: f32) -> &mut Self {
        self.b.seed = s.fract();
        self
    }

    /// Bevels are dropped far off, but a chamfer big enough to shape the piece (a rounded pad)
    /// stays.
    fn chamfer(&self, c: f32) -> f32 {
        if self.lod == Lod::Near || c >= SHAPING_CHAMFER { c } else { 0.0 }
    }

    fn segs(&self, n: u32) -> u32 {
        if self.lod == Lod::Near { n } else { (n / 2).max(6) }
    }

    pub fn block(
        &mut self,
        size: Vec3,
        top: Vec2,
        shift: Vec2,
        chamfer: f32,
        paint: Paint,
        xf: Affine3A,
    ) -> &mut Self {
        let c = self.chamfer(chamfer);
        self.b.block(size, top, shift, c, paint, self.to_bone * xf);
        self
    }

    pub fn cube(&mut self, size: Vec3, chamfer: f32, paint: Paint, xf: Affine3A) -> &mut Self {
        self.block(size, Vec2::ONE, Vec2::ZERO, chamfer, paint, xf)
    }

    pub fn lathe(&mut self, profile: &[(f32, f32)], segments: u32, paint: Paint, xf: Affine3A) -> &mut Self {
        let s = self.segs(segments);
        self.b.lathe(profile, s, paint, self.to_bone * xf);
        self
    }

    /// Part of a turned shape, from angle `from` to `to` round local +y (see
    /// [`Builder::lathe_arc`](kit::Builder::lathe_arc)); `segments` as for the whole turn.
    pub fn lathe_arc(
        &mut self,
        profile: &[(f32, f32)],
        segments: u32,
        from: f32,
        to: f32,
        paint: Paint,
        xf: Affine3A,
    ) -> &mut Self {
        let turn = (to - from).abs() / std::f32::consts::TAU;
        let s = ((self.segs(segments) as f32 * turn).ceil() as u32).max(2);
        self.b.lathe_arc(profile, s, from, to, paint, self.to_bone * xf);
        self
    }

    /// A chamfered hexahedron from its 8 corners in the suit's frame, indexed `x + 2y + 4z` (each
    /// bit 0 for the low side, 1 for the high), then placed by `xf`: faceted armour whose faces
    /// needn't be square to each other. Keep each face flat.
    pub fn hexa(&mut self, corners: [Vec3; 8], chamfer: f32, paint: Paint, xf: Affine3A) -> &mut Self {
        let c = self.chamfer(chamfer);
        let m = self.to_bone * xf;
        self.b.hexa(corners.map(|p| m.transform_point3(p)), c, paint);
        self
    }

    pub fn cylinder(
        &mut self,
        radius: f32,
        height: f32,
        segments: u32,
        paint: Paint,
        xf: Affine3A,
    ) -> &mut Self {
        let s = self.segs(segments);
        self.b.cylinder(radius, height, s, paint, self.to_bone * xf);
        self
    }

    pub fn sphere(&mut self, radius: f32, rings: u32, paint: Paint, xf: Affine3A) -> &mut Self {
        let r = self.segs(rings).max(4);
        self.b.sphere(radius, r, paint, self.to_bone * xf);
        self
    }

    /// A loft through rounded-rectangle hoops up local +y (see
    /// [`Builder::loft`](kit::Builder::loft)); `segments` round each hoop, halved far off.
    pub fn loft(&mut self, hoops: &[Hoop], n: f32, segments: u32, paint: Paint, xf: Affine3A) -> &mut Self {
        let s = self.segs(segments);
        self.b.loft(hoops, n, s, paint, self.to_bone * xf);
        self
    }

    pub fn extrude(&mut self, outline: &[Vec2], depth: f32, paint: Paint, xf: Affine3A) -> &mut Self {
        self.b.extrude(outline, depth, paint, self.to_bone * xf);
        self
    }

    /// Small detail, only up close.
    pub fn greeble(&mut self, f: impl FnOnce(&mut Self)) -> &mut Self {
        if self.lod == Lod::Near {
            f(self);
        }
        self
    }
}

/// The closest point to `p` on triangle `abc` (Ericson, Real-Time Collision Detection 5.1.5).
pub(crate) fn closest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let k = 1.0 / (va + vb + vc);
    a + ab * (vb * k) + ac * (vc * k)
}

/// How near the cockpit's eye a bone is left out of the view, m: past the cockpit's nearest.
pub const NEAR_EYE: f32 = 1.6;

/// The bones of `m` that come within `r` m of its cockpit's eye at rest (bit `Bone::index`): what
/// the cockpit view doesn't draw, the head it looks out of and a high collar, so nothing of the
/// suit's own stands in the cockpit hung round the eye. Its arms, legs and gun are further off, and
/// stay in view below.
pub fn near_eye_bones(m: &Model, r: f32) -> u32 {
    let eye = m.sockets.eye + Bone::Head.def().joint;
    let mut mask = 0;
    for bone in rig::ALL {
        let Some(mesh) = &m.bones[bone.index()] else { continue };
        let at = |k: u32| Vec3::from(mesh.positions[k as usize]) + bone.def().joint;
        let near = mesh.indices.as_chunks::<3>().0.iter().any(|tri| {
            let (a, b, c) = (at(tri[0]), at(tri[1]), at(tri[2]));
            eye.distance(closest_on_triangle(eye, a, b, c)) < r
        });
        if near || (bone == Bone::Head && m.sockets.eye_in_head) {
            mask |= 1 << bone.index();
        }
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_has_a_place_for_a_shoulder_decal() {
        for frame in FrameId::ALL {
            let model = build(frame, Lod::Near);
            let d = shoulder_decal(&model);
            let d = d.unwrap_or_else(|| panic!("{frame:?} has no outer face on its left shoulder"));
            assert!(d.normal.x > 0.5, "{frame:?} faces out: {d:?}");
            assert!((0.3..=1.6).contains(&d.size), "{frame:?}: {d:?}");
            assert!(d.pos.is_finite());
            // And the right, for a worn decal: facing out the other way.
            let r = shoulder_decal_right(&model);
            let r = r.unwrap_or_else(|| panic!("{frame:?} has no outer face on its right shoulder"));
            assert!(r.normal.x < -0.5, "{frame:?} faces out: {r:?}");
            assert!((0.3..=1.6).contains(&r.size) && r.pos.is_finite(), "{frame:?}: {r:?}");
        }
    }
    use bc_proto::WeaponKind;
    use bc_sim::content::{ArmSlot, Capsule, WeaponClass, weapon};

    /// Which side is which, on the suits as they're drawn: facing +z with y up, a suit's right is -x.
    /// The gun is in the right hand; the lamps are red to port and green to starboard; and the unit
    /// number on the right shoulder reads left to right to whoever stands beside it.
    #[test]
    fn every_suit_is_the_right_way_round() {
        /// The mean place, in the suit's frame, of what wears paint slot `slot`.
        fn wearing(m: &Model, slot: u8) -> Option<Vec3> {
            let mut at = Vec::new();
            for bone in rig::ALL {
                let Some(mesh) = &m.bones[bone.index()] else { continue };
                for (p, c) in mesh.positions.iter().zip(&mesh.colors) {
                    if (c[0] * 255.0).round() as u8 == slot {
                        at.push(Vec3::from(*p) + bone.def().joint);
                    }
                }
            }
            (!at.is_empty()).then(|| at.iter().copied().sum::<Vec3>() / at.len() as f32)
        }
        let (mut lamps, mut numbers) = (0, 0);
        for frame in FrameId::ALL {
            let m = build(frame, Lod::Near);
            if frame != FrameId::Aquila {
                assert!((m.sockets.muzzle + Bone::Weapon.def().joint).x < -1.0, "{frame:?}'s gun");
            }
            if let (Some(port), Some(starboard)) = (wearing(&m, 80), wearing(&m, 81)) {
                assert!(port.x > 0.5 && starboard.x < -0.5, "{frame:?}'s lamps: {port} {starboard}");
                lamps += 1;
            }
            // Standing at -x and looking at it, right is +z.
            let digit = |place: u8, segment: u8| wearing(&m, 96 + 7 * place + segment);
            if let (Some(tens), Some(units), Some(b), Some(f)) =
                (digit(0, 6), digit(1, 6), digit(0, 1), digit(0, 5))
            {
                assert!(tens.x < 0.0 && tens.z < units.z, "{frame:?}'s number: {tens} {units}");
                assert!(b.z > f.z && b.y > tens.y, "{frame:?}'s digits: {b} {f}");
                numbers += 1;
            }
        }
        assert!(lamps > 6 && numbers > 2, "{lamps} {numbers}");
    }

    #[test]
    fn every_frame_builds_within_budget() {
        for frame in FrameId::ALL {
            let near = build(frame, Lod::Near);
            let far = build(frame, Lod::Far);
            let (n, f) = (near.triangles(), far.triangles());
            // Up close a suit is the picture: the near level of detail is drawn only within a few
            // hundred metres (`bc-client`'s `suit_lod`), so it can spend what the look needs.
            assert!(n > 2_000 && n < 40_000, "{frame:?} near: {n} triangles");
            assert!(f * 2 < n, "{frame:?} far ({f}) should be well under near ({n})");
            for (i, m) in near.bones.iter().enumerate() {
                let Some(m) = m else { continue };
                assert_eq!(m.positions.len(), m.normals.len());
                assert_eq!(m.positions.len(), m.colors.len());
                assert!(m.indices.iter().all(|&k| (k as usize) < m.positions.len()), "bone {i}");
                assert!(m.normals.iter().all(|n| (Vec3::from(*n).length() - 1.0).abs() < 1e-3));
            }
            assert!(near.bones[Bone::Torso.index()].is_some() && near.bones[Bone::Weapon.index()].is_some());
            assert!(!near.sockets.nozzles.is_empty());
        }
    }

    /// Whatever a bone carries stays near its hit capsule, so what's drawn is what's hit.
    #[test]
    fn armour_stays_near_its_hitbox() {
        let dist = |p: Vec3, c: &Capsule| {
            let t = ((p - c.a).dot(c.b - c.a) / (c.b - c.a).length_squared()).clamp(0.0, 1.0);
            (p - (c.a + (c.b - c.a) * t)).length() - c.r
        };
        for frame in FrameId::ALL {
            // The simulation's capsules for this frame (bc_sim::content::frames), by part: the
            // humanoid ones, or Aquila's as an aircraft.
            let caps = &bc_sim::content::frame(frame).capsules;
            let m = build(frame, Lod::Near);
            for bone in rig::ALL {
                // Weapons, shields, wings and props reach well beyond the body by design.
                if matches!(bone, Bone::Weapon | Bone::Shield | Bone::WingL | Bone::WingR | Bone::Props) {
                    continue;
                }
                let Some(mesh) = &m.bones[bone.index()] else { continue };
                let cap = &caps[bone.def().part as usize];
                let worst = mesh
                    .positions
                    .iter()
                    .map(|p| dist(Vec3::from(*p) + bone.def().joint, cap))
                    .fold(f32::MIN, f32::max);
                assert!(worst < 2.6, "{frame:?} {bone:?} reaches {worst:.1} m outside its hitbox");
            }
        }
    }

    /// Whether the ray from `o` along `d` meets triangle `abc` (Möller-Trumbore).
    fn ray_meets(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> bool {
        let (e1, e2) = (b - a, c - a);
        let p = d.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-9 {
            return false;
        }
        let s = o - a;
        let u = s.dot(p) / det;
        let q = s.cross(e1);
        let v = d.dot(q) / det;
        (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && e2.dot(q) / det > 0.0
    }

    /// The cockpit view sees out: from each frame's eye, nothing the view still draws (all of the
    /// suit but a head the eye is inside) comes within the camera's near plane, or stands in the way
    /// of the aim's central cone. The camera looks along the aim, which the suit turns to face.
    #[test]
    fn the_cockpit_sees_out() {
        // The camera's near plane (m), and the cone round the crosshair that must be clear.
        const NEAR: f32 = 0.5;
        let cone = 15f32.to_radians();
        let mut rays = vec![Vec3::Z];
        for ring in 1..=3 {
            let tilt = cone * ring as f32 / 3.0;
            for k in 0..16 {
                let spin = std::f32::consts::TAU * k as f32 / 16.0;
                rays.push(Vec3::new(tilt.sin() * spin.cos(), tilt.sin() * spin.sin(), tilt.cos()));
            }
        }
        for frame in FrameId::ALL {
            let m = build(frame, Lod::Near);
            let eye = m.sockets.eye + Bone::Head.def().joint;
            for bone in rig::ALL {
                if bone == Bone::Head && m.sockets.eye_in_head {
                    continue;
                }
                let Some(mesh) = &m.bones[bone.index()] else { continue };
                let at = |k: u32| Vec3::from(mesh.positions[k as usize]) + bone.def().joint;
                for tri in mesh.indices.as_chunks::<3>().0 {
                    let (a, b, c) = (at(tri[0]), at(tri[1]), at(tri[2]));
                    if (b - a).cross(c - a).length_squared() < 1e-10 {
                        continue;
                    }
                    let near = eye.distance(closest_on_triangle(eye, a, b, c));
                    assert!(near >= NEAR, "{frame:?} {bone:?} is {near:.2} m from the cockpit's eye");
                    if let Some(d) = rays.iter().find(|&&d| ray_meets(eye, d, a, b, c)) {
                        panic!("{frame:?} {bone:?} blocks the cockpit's view along {d}");
                    }
                }
            }
        }
    }

    /// A suit put together from several frames takes each section's bones and sockets from its
    /// own frame's design: the same shapes, paints and panel seeds (only the occlusion, baked over
    /// the suit they make together, differs), a head set where the body's own sat.
    #[test]
    fn parts_come_from_their_frames() {
        let humanoids: Vec<FrameId> = FrameId::ALL.into_iter().filter(|f| *f != FrameId::Aquila).collect();
        let whole = |f: FrameId| build(f, Lod::Near);
        let head_base = |f: FrameId| {
            let mut d = Designer::new(Lod::Near);
            frames::design(f, &mut d);
            d.head_base
        };
        let same = |a: &Option<MeshData>, b: &Option<MeshData>, lift: f32| match (a, b) {
            (Some(x), Some(y)) => {
                x.positions.len() == y.positions.len()
                    && x.positions
                        .iter()
                        .zip(&y.positions)
                        .all(|(p, q)| (Vec3::from(*p) - Vec3::from(*q) - Vec3::Y * lift).length() < 1e-5)
                    && x.indices == y.indices
                    && x.colors.iter().zip(&y.colors).all(|(p, q)| p[..3] == q[..3])
            }
            (None, None) => true,
            _ => false,
        };
        for (k, &a) in humanoids.iter().enumerate() {
            let b = humanoids[(k + 1) % humanoids.len()];
            let (ma, mb) = (whole(a), whole(b));
            for section in Section::ALL {
                let parts = Parts::whole(a).with(section, b);
                assert_eq!(parts.frame(section), b);
                let m = build_parts(parts, Lod::Near);
                let lift = head_base(parts.body) - head_base(parts.head);
                for bone in rig::ALL {
                    let src = if Section::of(bone) == section { &mb } else { &ma };
                    let i = bone.index();
                    let dy = if bone == Bone::Head { lift } else { 0.0 };
                    assert!(same(&m.bones[i], &src.bones[i], dy), "{a:?} with {b:?}'s {section:?}: {bone:?}");
                }
                let from = |s: Section| if s == section { &mb.sockets } else { &ma.sockets };
                let got = &m.sockets;
                assert_eq!(
                    (got.eye, got.eye_in_head),
                    (from(Section::Head).eye + Vec3::Y * lift, from(Section::Head).eye_in_head)
                );
                assert_eq!(
                    (got.muzzle, got.blade_right),
                    (from(Section::Weapon).muzzle, from(Section::Weapon).blade_right)
                );
                let arms = from(Section::Arms);
                assert_eq!(
                    (got.saber, got.blade_left, got.talon, got.flame),
                    (arms.saber, arms.blade_left, arms.talon, arms.flame)
                );
                assert_eq!(got.nozzles, from(Section::Backpack).nozzles);
                assert_eq!(got.soles, from(Section::Legs).soles);
                let want: Vec<_> = [&ma.sockets, &mb.sockets]
                    .into_iter()
                    .zip([a, b])
                    .flat_map(|(s, f)| s.missiles.iter().filter(move |(bone, _)| parts.of(*bone) == f))
                    .copied()
                    .collect();
                assert_eq!(got.missiles.len(), want.len(), "{a:?} with {b:?}'s {section:?}: missile hatches");
                assert!(want.iter().all(|w| got.missiles.contains(w)));
            }
        }
    }

    /// The prototype pair's own sockets: the Sagittarius's cable from its generator to its
    /// cannon, and a racked ward disc on the Corona for every one the simulation counts, each with
    /// a mesh to fly out.
    #[test]
    fn the_prototypes_have_their_cable_and_wards() {
        let sag = build(FrameId::Sagittarius, Lod::Near);
        let (from, to) = sag.sockets.cable.expect("the Sagittarius's cable");
        let at = |bone: Bone, p: Vec3| p + bone.def().joint;
        let length = at(Bone::Backpack, from).distance(at(Bone::Weapon, to));
        assert!(length > 0.5 && length < 6.0, "a cable {length:.1} m long at rest");
        assert!(sag.sockets.wards.is_empty());
        let cor = build(FrameId::Corona, Lod::Near);
        assert_eq!(cor.sockets.wards.len(), bc_sim::content::WARDS);
        assert!(cor.sockets.cable.is_none());
        for (p, d) in &cor.sockets.wards {
            assert!((d.length() - 1.0).abs() < 1e-3);
            // Racked behind the shoulders, faces looking back.
            assert!(p.z < -2.0 && p.y > 4.0 && d.z < -0.5, "a ward disc at {p} facing {d}");
        }
        for lod in LODS {
            let m = ward_disc(lod);
            assert!(m.indices.len() / 3 > 50 && m.indices.len() / 3 < 600);
        }
        // Swapping the weapon off the Sagittarius leaves no cable dangling.
        let mixed =
            build_parts(Parts::whole(FrameId::Sagittarius).with(Section::Weapon, FrameId::Argo), Lod::Near);
        assert!(mixed.sockets.cable.is_none());
    }

    /// Every humanoid frame stands on its soles at the rig's 9.07 m with nothing of it lower, its
    /// toes drawn on their own hinged bones, and verniers in its soles that fire down: at least
    /// one under each heel and each toe, clear of the ground.
    #[test]
    fn the_feet_hinge_at_the_toes_and_their_soles_fire() {
        for frame in FrameId::ALL.into_iter().filter(|f| *f != FrameId::Aquila) {
            let m = build(frame, Lod::Near);
            let lowest = rig::ALL
                .iter()
                .filter_map(|b| m.bones[b.index()].as_ref().map(|mesh| (b.def().joint.y, mesh)))
                .flat_map(|(y, mesh)| mesh.positions.iter().map(move |p| p[1] + y))
                .fold(f32::MAX, f32::min);
            assert!((lowest - frames::SOLE).abs() < 1e-3, "{frame:?}: its lowest point is at {lowest} m");
            for toe in [Bone::ToeL, Bone::ToeR] {
                assert!(m.bones[toe.index()].is_some(), "{frame:?} draws nothing on {toe:?}");
            }
            for bone in [Bone::FootL, Bone::FootR, Bone::ToeL, Bone::ToeR] {
                let under = m.sockets.soles.iter().filter(|(b, p, dir)| {
                    *b == bone && dir.y < -0.99 && p.y + bone.def().joint.y > frames::SOLE
                });
                assert!(under.count() > 0, "{frame:?}: no vernier under {bone:?}");
            }
        }
    }

    /// Each bone's place in a pose (its turns about its joint, each relative to its parent's), as
    /// a map from the suit's frame at rest.
    fn posed(pose: &dyn Fn(Bone) -> glam::Quat) -> Vec<Affine3A> {
        let mut world = vec![Affine3A::IDENTITY; BONES];
        // Parents come before their children in `rig::ALL`.
        for bone in rig::ALL {
            let def = bone.def();
            let turn = Affine3A::from_translation(def.joint)
                * Affine3A::from_quat(pose(bone))
                * Affine3A::from_translation(-def.joint);
            world[bone.index()] = def.parent.map_or(Affine3A::IDENTITY, |p| world[p.index()]) * turn;
        }
        world
    }

    /// A bone's triangles in the suit's frame, posed.
    fn triangles(m: &Model, bone: Bone, world: &[Affine3A]) -> Vec<[Vec3; 3]> {
        let Some(mesh) = &m.bones[bone.index()] else { return Vec::new() };
        let place = world[bone.index()];
        let at = |k: u32| place.transform_point3(Vec3::from(mesh.positions[k as usize]) + bone.def().joint);
        mesh.indices.as_chunks::<3>().0.iter().map(|t| [at(t[0]), at(t[1]), at(t[2])]).collect()
    }

    /// Whether the segment `p`..`q` passes through triangle `abc` (touching doesn't count).
    fn segment_crosses(p: Vec3, q: Vec3, [a, b, c]: [Vec3; 3]) -> bool {
        let (d, e1, e2) = (q - p, b - a, c - a);
        let h = d.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-9 {
            return false;
        }
        let s = p - a;
        let u = s.dot(h) / det;
        let r = s.cross(e1);
        let v = d.dot(r) / det;
        let t = e2.dot(r) / det;
        const IN: f32 = 1e-3;
        u > IN && v > IN && u + v < 1.0 - IN && t > IN && t < 1.0 - IN
    }

    /// How many triangles of `a` pass through triangles of `b` (an edge of either through the
    /// other), found through a grid of cells over `b`.
    fn crossings(a: &[[Vec3; 3]], b: &[[Vec3; 3]]) -> usize {
        const CELL: f32 = 0.5;
        let bounds = |t: &[Vec3; 3]| (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
        let cell = |p: Vec3| (p / CELL).floor().as_ivec3();
        let mut grid: std::collections::HashMap<glam::IVec3, Vec<usize>> = std::collections::HashMap::new();
        for (k, t) in b.iter().enumerate() {
            let (lo, hi) = bounds(t);
            let (c0, c1) = (cell(lo), cell(hi));
            for x in c0.x..=c1.x {
                for y in c0.y..=c1.y {
                    for z in c0.z..=c1.z {
                        grid.entry(glam::IVec3::new(x, y, z)).or_default().push(k);
                    }
                }
            }
        }
        let mut seen = vec![usize::MAX; b.len()];
        let mut count = 0;
        for (i, ta) in a.iter().enumerate() {
            let (lo, hi) = bounds(ta);
            let (c0, c1) = (cell(lo), cell(hi));
            let mut hit = false;
            'cells: for x in c0.x..=c1.x {
                for y in c0.y..=c1.y {
                    for z in c0.z..=c1.z {
                        for &k in grid.get(&glam::IVec3::new(x, y, z)).into_iter().flatten() {
                            if seen[k] == i {
                                continue;
                            }
                            seen[k] = i;
                            let tb = &b[k];
                            let (blo, bhi) = bounds(tb);
                            if blo.cmpgt(hi).any() || bhi.cmplt(lo).any() {
                                continue;
                            }
                            let edges = |t: &[Vec3; 3]| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])];
                            if edges(ta).iter().any(|&(p, q)| segment_crosses(p, q, *tb))
                                || edges(tb).iter().any(|&(p, q)| segment_crosses(p, q, *ta))
                            {
                                hit = true;
                                break 'cells;
                            }
                        }
                    }
                }
            }
            count += usize::from(hit);
        }
        count
    }

    /// What `held` passes through in a pose: each other bone (but those it's held by, and the
    /// shield pods, which fly round the suit) and how many of its triangles cross that bone's.
    fn passes_through(m: &Model, held: Bone, by: &[Bone], world: &[Affine3A]) -> Vec<(Bone, usize)> {
        let mine = triangles(m, held, world);
        rig::ALL
            .into_iter()
            .filter(|&b| b != held && b != Bone::Props && !by.contains(&b))
            .filter_map(|b| {
                let n = crossings(&mine, &triangles(m, b, world));
                (n > 0).then_some((b, n))
            })
            .collect()
    }

    /// Every frame holds what it holds clear of itself as the client poses it: a gun in the right
    /// hand at the ready and carried ([`hold`]), and anything else in the right hand, a shield and
    /// the hands themselves with the arms at its sides. None of it passes through the suit.
    #[test]
    fn what_a_suit_holds_clears_it() {
        let rest = posed(&|b| hold::Hold::Rest.turn(b));
        let mut faults = Vec::new();
        for frame in FrameId::ALL.into_iter().filter(|f| *f != FrameId::Aquila) {
            let m = build(frame, Lod::Near);
            let gun = bc_sim::content::frame(frame).loadout[0].is_some_and(|mount| {
                mount.arm == ArmSlot::Right
                    && matches!(weapon(mount.weapon).class, WeaponClass::Beam | WeaponClass::Ballistic)
            });
            let poses: Vec<(String, Vec<Affine3A>)> = if gun {
                [hold::Hold::Ready, hold::Hold::Carried]
                    .iter()
                    .map(|&h| (format!("{h:?}"), posed(&|b| h.turn(b))))
                    .collect()
            } else {
                vec![("at rest".into(), rest.clone())]
            };
            for (name, world) in &poses {
                let hits = passes_through(&m, Bone::Weapon, &[Bone::HandR], world);
                if !hits.is_empty() {
                    faults.push(format!("{frame:?}'s weapon {name} passes through {hits:?}"));
                }
            }
            let hits = passes_through(&m, Bone::Shield, &[Bone::ForearmL, Bone::HandL], &rest);
            if !hits.is_empty() {
                faults.push(format!("{frame:?}'s shield passes through {hits:?}"));
            }
            // The hands hang clear of the body, holding what they hold.
            for (hand, by) in
                [(Bone::HandR, [Bone::ForearmR, Bone::Weapon]), (Bone::HandL, [Bone::ForearmL, Bone::Shield])]
            {
                let hits = passes_through(&m, hand, &by, &rest);
                if !hits.is_empty() {
                    faults.push(format!("{frame:?}'s {hand:?} passes through {hits:?}"));
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// Every frame is drawn as itself: no two build the same mesh.
    #[test]
    fn every_frame_has_its_own_design() {
        let models = FrameId::ALL.map(|f| (f, build(f, Lod::Near)));
        for (i, (a, ma)) in models.iter().enumerate() {
            for (b, mb) in &models[i + 1..] {
                let same = ma.bones.iter().zip(&mb.bones).all(|pair| match pair {
                    (Some(x), Some(y)) => {
                        x.positions == y.positions && x.indices == y.indices && x.colors == y.colors
                    }
                    (None, None) => true,
                    _ => false,
                });
                assert!(!same, "{a:?} and {b:?} build the same mesh");
            }
        }
    }

    /// The cockpit view leaves out what's at the pilot's eye (the head it's in, a high collar), and
    /// never the arms, the legs or the gun, which stay in view below it.
    #[test]
    fn the_cockpit_hides_only_what_is_at_the_eye() {
        for frame in FrameId::ALL {
            let m = build(frame, Lod::Near);
            let mask = near_eye_bones(&m, NEAR_EYE);
            if m.sockets.eye_in_head {
                assert!(mask & (1 << Bone::Head.index()) != 0, "{frame:?} keeps its head in the view");
            }
            for bone in [
                Bone::UpperArmL,
                Bone::UpperArmR,
                Bone::ForearmL,
                Bone::ForearmR,
                Bone::HandL,
                Bone::HandR,
                Bone::Weapon,
                Bone::ThighL,
                Bone::ThighR,
                Bone::FootL,
                Bone::FootR,
            ] {
                assert!(mask & (1 << bone.index()) == 0, "{frame:?} hides its {bone:?}");
            }
        }
    }

    /// The cockpit's eye at rest is where the simulation's pilot looks from (`FrameSpec::eye`): the
    /// crosshair is the line from it along the aim, and shots converge on the point the pilot sees
    /// on that line, so the camera the client puts there must be exactly it.
    #[test]
    fn the_cockpit_eye_is_the_simulations() {
        for frame in FrameId::ALL {
            let m = build(frame, Lod::Near);
            let eye = m.sockets.eye + Bone::Head.def().joint;
            let sim = bc_sim::content::frame(frame).eye();
            assert!(eye.distance(sim) < 0.02, "{frame:?}: the model's eye is {eye}, the simulation's {sim}");
        }
    }

    /// A frame whose kit (the simulation's loadout and special mounts) has blades, a fang, a
    /// flamethrower or missiles says where they are, and every socket sits on its bone's mesh.
    #[test]
    fn kits_have_their_sockets() {
        let unit = |d: Vec3| (d.length() - 1.0).abs() < 1e-3;
        for frame in FrameId::ALL {
            let m = build(frame, Lod::Near);
            let s = &m.sockets;
            // Within half a metre of the bone's mesh bounds (sockets are in the bone's space).
            let on = |bone: Bone, p: Vec3| {
                m.bones[bone.index()].as_ref().is_some_and(|mesh| {
                    let (lo, hi) = mesh.positions.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), q| {
                        (lo.min(Vec3::from(*q)), hi.max(Vec3::from(*q)))
                    });
                    let margin = Vec3::splat(0.5);
                    p.cmpge(lo - margin).all() && p.cmple(hi + margin).all()
                })
            };
            let placed = |bone: Bone, socket: Option<(Vec3, Vec3)>| {
                socket.is_some_and(|(p, d)| on(bone, p) && unit(d))
            };
            let spec = bc_sim::content::frame(frame);
            for mount in spec.loadout.iter().chain(&spec.special_mounts).flatten() {
                let has = match (weapon(mount.weapon).class, mount.weapon, mount.arm) {
                    (WeaponClass::Melee, WeaponKind::BeamSaber, _) => {
                        on(Bone::HandL, s.saber.0) && unit(s.saber.1)
                    }
                    (WeaponClass::Melee, WeaponKind::Talon, _) => placed(Bone::HandR, s.talon),
                    (WeaponClass::Melee, _, ArmSlot::Left) => placed(Bone::HandL, s.blade_left),
                    (WeaponClass::Melee, _, ArmSlot::Right) => placed(Bone::Weapon, s.blade_right),
                    (WeaponClass::Melee, _, ArmSlot::Both) => {
                        placed(Bone::HandL, s.blade_left) && placed(Bone::Weapon, s.blade_right)
                    }
                    (WeaponClass::Cone, ..) => placed(Bone::HandR, s.flame),
                    // Leg pods on the legs; the others elsewhere (the shoulders).
                    (WeaponClass::Missile, _, arm) => s.missiles.iter().any(|&(bone, p)| {
                        (bone.def().part == bc_proto::Part::Legs) == (arm == ArmSlot::LegPods) && on(bone, p)
                    }),
                    _ => true,
                };
                assert!(has, "{frame:?} has no socket on its model for its {:?}", mount.weapon);
            }
            // The client turns the left arm from the saber's rest direction, whatever the kit.
            assert!(unit(s.saber.1), "{frame:?} saber direction");
            assert!(!s.eye_in_head || on(Bone::Head, s.eye), "{frame:?} cockpit eye is off its head");
            assert!(on(Bone::Weapon, s.muzzle), "{frame:?} muzzle");
            for &(p, d) in &s.nozzles {
                assert!(on(Bone::Backpack, p) && unit(d), "{frame:?} nozzle at {p}");
            }
            for &(bone, p) in &s.missiles {
                assert!(on(bone, p), "{frame:?} missile hatch at {p} is off {bone:?}");
            }
            for &(bone, p, dir) in &s.soles {
                assert!(on(bone, p) && unit(dir), "{frame:?} vernier at {p} is off {bone:?}");
            }
            for (bone, socket) in [
                (Bone::HandL, s.blade_left),
                (Bone::Weapon, s.blade_right),
                (Bone::HandR, s.talon),
                (Bone::HandR, s.flame),
            ] {
                if let Some((p, d)) = socket {
                    assert!(on(bone, p) && unit(d), "{frame:?} socket at {p} is off {bone:?}");
                }
            }
        }
    }
}
