//! The suit skeleton: bones, where their joints sit at rest, and which hit-box part each belongs
//! to. Every frame shares it. The rest pose follows the simulation's humanoid capsules
//! (`bc_sim::content::frames`), so what's drawn is where the server's shots land.
//!
//! Its proportions are anime mecha's: the head about a tenth of the height, the hips a little above the suit's middle, the knee well
//! above the shin's middle (three-fifths of the way down), long shins and tall feet. The sole is
//! 9.07 m under the origin. Each foot's toes hinge across its ball, low over the sole, as a kit's
//! do, so a foot can roll onto them as it pushes off and curl them under kneeling.

use bc_proto::Part;
use glam::Vec3;

/// A bone. Parents come before their children.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bone {
    /// The root: the lower torso, at the suit's origin.
    Torso,
    Chest,
    Head,
    /// Hips and skirt armour.
    Waist,
    ThighL,
    ShinL,
    FootL,
    ThighR,
    ShinR,
    FootR,
    /// Shoulder armour, which rides the shoulder joint.
    ShoulderL,
    UpperArmL,
    ForearmL,
    HandL,
    ShoulderR,
    UpperArmR,
    ForearmR,
    HandR,
    Backpack,
    WingL,
    WingR,
    /// The main weapon, in the right hand.
    Weapon,
    /// A shield on the left forearm.
    Shield,
    /// Things that float free round the suit (the Cetus's shield pods).
    Props,
    /// The toes, hinged across the ball of each foot (last, so the bones before them keep their
    /// places).
    ToeL,
    ToeR,
}

pub const BONES: usize = 26;

/// A bone's place in the skeleton.
#[derive(Clone, Copy, Debug)]
pub struct BoneDef {
    pub parent: Option<Bone>,
    /// The joint, in the suit's frame at rest (x to its left, y up, z forward; origin at the torso).
    pub joint: Vec3,
    pub part: Part,
}

/// From the designs' space to the suit's frame, and back. Suits are drawn as one faces the way they do
/// (x to the right, y up, z forward), but the world is right-handed: facing +z with y up, a suit's
/// right is -x. So what's drawn is mirrored once, as it leaves this crate (`crate::build_parts`).
pub const fn mirror(p: Vec3) -> Vec3 {
    Vec3::new(-p.x, p.y, p.z)
}

/// (The joint as the designs have it: x to the right.)
const fn def(parent: Option<Bone>, joint: [f32; 3], part: Part) -> BoneDef {
    BoneDef { parent, joint: mirror(Vec3::new(joint[0], joint[1], joint[2])), part }
}

use Bone::*;

/// Every bone, in [`Bone`] order.
pub const ALL: [Bone; BONES] = [
    Torso, Chest, Head, Waist, ThighL, ShinL, FootL, ThighR, ShinR, FootR, ShoulderL, UpperArmL, ForearmL,
    HandL, ShoulderR, UpperArmR, ForearmR, HandR, Backpack, WingL, WingR, Weapon, Shield, Props, ToeL, ToeR,
];

const DEFS: [BoneDef; BONES] = [
    def(None, [0.0, 0.0, 0.0], Part::Torso),
    def(Some(Torso), [0.0, 2.2, 0.0], Part::Torso),
    def(Some(Chest), [0.0, 5.9, 0.15], Part::Head),
    def(Some(Torso), [0.0, 1.9, 0.0], Part::Torso),
    // Legs: hip, knee, ankle, splayed a little at rest (the line art's stance).
    def(Some(Waist), [-1.4, 1.55, 0.0], Part::Legs),
    def(Some(ThighL), [-1.55, -2.15, 0.25], Part::Legs),
    def(Some(ShinL), [-1.75, -7.6, 0.05], Part::Legs),
    def(Some(Waist), [1.4, 1.55, 0.0], Part::Legs),
    def(Some(ThighR), [1.55, -2.15, 0.25], Part::Legs),
    def(Some(ShinR), [1.75, -7.6, 0.05], Part::Legs),
    // Arms: shoulder armour and joint, elbow, wrist; along the arm capsules.
    def(Some(Chest), [-3.1, 4.5, 0.0], Part::ArmL),
    def(Some(ShoulderL), [-3.3, 4.2, 0.0], Part::ArmL),
    def(Some(UpperArmL), [-3.4, 2.4, 0.5], Part::ArmL),
    def(Some(ForearmL), [-3.5, 0.6, 1.1], Part::ArmL),
    def(Some(Chest), [3.1, 4.5, 0.0], Part::ArmR),
    def(Some(ShoulderR), [3.3, 4.2, 0.0], Part::ArmR),
    def(Some(UpperArmR), [3.4, 2.4, 0.5], Part::ArmR),
    def(Some(ForearmR), [3.5, 0.6, 1.1], Part::ArmR),
    def(Some(Chest), [0.0, 4.1, -2.1], Part::Backpack),
    def(Some(Backpack), [-1.2, 4.9, -3.0], Part::Backpack),
    def(Some(Backpack), [1.2, 4.9, -3.0], Part::Backpack),
    def(Some(HandR), [3.5, 0.3, 1.3], Part::ArmR),
    def(Some(ForearmL), [-4.3, 1.5, 0.8], Part::ArmL),
    def(Some(Torso), [0.0, 0.0, 0.0], Part::Torso),
    // The toes' hinge: across the ball of the foot, 0.3 m over the sole.
    def(Some(FootL), [-1.75, -8.77, 1.3], Part::Legs),
    def(Some(FootR), [1.75, -8.77, 1.3], Part::Legs),
];

impl Bone {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn def(self) -> &'static BoneDef {
        &DEFS[self.index()]
    }

    /// The joint's rest offset from its parent's joint (the bone's rest translation).
    pub fn rest(self) -> Vec3 {
        let d = self.def();
        d.joint - d.parent.map_or(Vec3::ZERO, |p| p.def().joint)
    }
}

/// Left or right, for building both sides from one description of the right, in the designs' space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    L,
    R,
}

impl Side {
    pub const BOTH: [Side; 2] = [Side::L, Side::R];

    /// -1 on the left, 1 on the right.
    pub fn sign(self) -> f32 {
        match self {
            Side::L => -1.0,
            Side::R => 1.0,
        }
    }

    pub fn pick<T>(self, left: T, right: T) -> T {
        match self {
            Side::L => left,
            Side::R => right,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parents_come_first_and_indices_match() {
        for (i, b) in ALL.iter().enumerate() {
            assert_eq!(b.index(), i);
            if let Some(p) = b.def().parent {
                assert!(p.index() < i, "{b:?} comes before its parent");
            }
        }
    }

    #[test]
    fn sides_mirror() {
        for (l, r) in [
            (ThighL, ThighR),
            (ShinL, ShinR),
            (FootL, FootR),
            (ToeL, ToeR),
            (HandL, HandR),
            (UpperArmL, UpperArmR),
        ] {
            let (a, b) = (l.def().joint, r.def().joint);
            assert_eq!(a, mirror(b));
            // Facing +z with y up, its right is that way crossed with up: -x.
            assert!(b.dot(Vec3::Z.cross(Vec3::Y)) > 0.0, "{r:?} is on its left");
        }
    }
}
