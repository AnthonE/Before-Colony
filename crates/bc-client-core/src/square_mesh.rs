//! What stands on a lift's square, as meshes (`bc_sim::colony::square` says what and where): built into
//! its cell's mesh with the rest of it (`town_mesh`), so it's drawn, lit, hazed and painted as the town is.
//!
//! **The First Argo** on Hub Gate's square is the Argo itself (`bc_model`), posed once and baked into
//! the cell ([`Surface::Suit`]): its paint in `g`, [`BRIGHT`] or [`BEVEL`] in `b`, and its baked
//! shade where the town's other faces have their seed.

use std::sync::OnceLock;

use bc_model::paint;
use bc_model::rig::{self, BONES, Bone};
use bc_model::{Lod, Model, hold::Hold};
use bc_proto::FrameId;
use bc_sim::colony::square::{self, BED_H, Court, Plan, SEAT, STALL_H, Stand, Thing};
use bc_sim::colony::street;
use bc_sim::colony::town::{self, BlockId, TownBox};
use glam::{Mat3, Quat, Vec3, Vec3Swizzles};

use crate::piece_mesh::PieceMesh;
use crate::station::Sign;
use crate::town_mesh::{Builder, Surface, along, bend, colour, up};

/// A suit's paint that glows (its eyes, its lights), and the bevels that catch the light (`b` of a
/// [`Surface::Suit`]'s colour).
pub const BRIGHT: u8 = 1;
pub const BEVEL: u8 = 2;
/// What's under a stall's light (`b` of a [`Surface::Trim`]'s or a [`Surface::Awning`]'s colour).
pub const LIT: u8 = 1;

/// The palette's paints used here (`station::PAINT`): white panels, black, orange, hull grey; and the
/// flowers', a bed one of them.
const WHITE: u8 = 0;
const BLACK: u8 = 5;
const ORANGE: u8 = 6;
const STONE: u8 = 10;
const FLOWERS: [u8; 4] = [7, 4, 6, WHITE];

/// What the stalls sell, by their boards.
const STALLS: [&str; 8] = ["NOODLES", "COFFEE", "FRUIT", "NEWS", "BREAD", "TEA", "TOOLS", "FLOWERS"];

/// The square's lamps in a block's own measure (`square::Plan`), and how tall they are, m.
const LAMPS: [(f32, f32); 6] =
    [(17.0, 25.0), (45.0, 25.0), (17.0, 59.0), (45.0, 59.0), (73.0, 35.0), (73.0, 63.0)];
const LAMP_H: f32 = 5.2;
/// The banners' poles either side of a court, in its measure, how tall they are, and a banner's size, m.
const BANNERS: [(f32, f32); 2] = [(17.5, 57.0), (38.5, 57.0)];
const POLE_H: f32 = 11.0;
const BANNER: (f32, f32) = (1.7, 6.0);
/// The post that says CABS: how far past a rank's front cab, and across the ring (on the pavement), m.
const CABS_PAST: f32 = 5.5;
const CABS_X: f32 = 35.4;

/// The quarter's own colour in the palette, of a district's paint.
fn quarter(paint: u8) -> u8 {
    [1, 2, 3, 4][usize::from(paint / 4).min(3)]
}

/// Everything standing on square block `id`, drawn near; its district's paint `paint`.
pub(crate) fn near(b: &mut Builder, id: BlockId, paint: u8) {
    let own = quarter(paint);
    let mut n = 0u8;
    square::each_thing(id, &mut |s| {
        n = n.wrapping_add(1);
        let seed = (town::mix(u32::from(id.cell), u32::from(id.column), 0x5C_A7 + u32::from(n)) >> 7) as u8;
        thing(b, &s, own, seed);
    });
    let Some(plan) = Plan::of(id) else { return };
    for (u, v) in LAMPS {
        let (x, t) = plan.at(u, v);
        let post = colour(Surface::Trim, 9, 0, 0);
        b.solid(&TownBox::new(x - 0.09, x + 0.09, t - 0.09, t + 0.09, 0.0, LAMP_H), post);
        b.solid(&TownBox::new(x - 0.55, x + 0.55, t - 0.55, t + 0.55, LAMP_H, LAMP_H + 0.12), post);
        let glow = colour(Surface::Glow, 0, 1, 0);
        b.solid(&TownBox::new(x - 0.3, x + 0.3, t - 0.3, t + 0.3, LAMP_H - 0.4, LAMP_H), glow);
    }
    for (u, v) in BANNERS {
        let (x, t) = plan.at(u, v);
        let post = colour(Surface::Trim, WHITE, 0, 0);
        b.solid(&TownBox::new(x - 0.08, x + 0.08, t - 0.08, t + 0.08, 0.0, POLE_H), post);
        b.solid(&TownBox::new(x - 1.0, x + 1.0, t - 0.05, t + 0.05, POLE_H - 0.6, POLE_H - 0.5), post);
        // The banner: the quarter's colour, a white stripe down it, hung either side of its pole.
        let (w, h) = (0.5 * BANNER.0, (POLE_H - 0.6 - BANNER.1, POLE_H - 0.6));
        for face in [-1.0f32, 1.0] {
            let at = t + face * 0.1;
            b.wall_x(at, (x - w, x + w), h, face, colour(Surface::Trim, own, 0, 0), |x, y| [x, y]);
            let stripe = (h.0 + 0.7, h.0 + 1.1);
            b.wall_x(at + face * 0.01, (x - w, x + w), stripe, face, post, |x, y| [x, y]);
        }
    }
}

/// Its statue as it's seen past the near cells: a suit in a few boxes.
pub(crate) fn far(b: &mut Builder, id: BlockId) {
    if square::court(id) != Court::FirstArgo {
        return;
    }
    let Some((x, t)) = Plan::of(id).map(|p| p.at(square::COURT.0, square::COURT.1)) else { return };
    let h = square::PLINTH.1;
    for (x0, x1, h0, h1, paint) in [
        (-2.9, -0.9, 0.0, 9.6, 1),
        (0.9, 2.9, 0.0, 9.6, 1),
        (-2.2, 2.2, 9.6, 14.2, WHITE),
        (-4.4, -2.4, 8.4, 14.4, 1),
        (2.4, 4.4, 8.4, 14.4, 1),
        (-0.8, 0.8, 14.2, 16.6, 1),
    ] {
        let bx = TownBox::new(x + x0, x + x1, t - 1.4, t + 1.4, h + h0, h + h1);
        b.boxed(&bx, colour(Surface::Trim, paint, 0, 0), None, 0.0);
    }
}

fn thing(b: &mut Builder, s: &Stand, own: u8, seed: u8) {
    let bx = s.b;
    let stone = colour(Surface::Trim, STONE, 0, seed);
    let leaves = colour(Surface::Foliage, 0, 0, seed);
    let mid = (0.5 * (bx.x0 + bx.x1), 0.5 * (bx.t0 + bx.t1));
    match s.thing {
        Thing::Hedge => {
            b.boxed(&bx, stone, Some(leaves), 0.0);
            // The hedge down the bed's middle, a strip of flowers either side of it.
            let hedge = TownBox { x0: mid.0 - 0.55, x1: mid.0 + 0.55, h0: BED_H, h1: 1.05, ..bx.inset(0.25) };
            b.boxed(&hedge, leaves, Some(leaves), 0.0);
            let petals = colour(Surface::Foliage, FLOWERS[usize::from(seed % 4)] + 1, 0, seed);
            for (x0, x1) in [(bx.x0 + 0.15, mid.0 - 0.6), (mid.0 + 0.6, bx.x1 - 0.15)] {
                let row = TownBox { x0, x1, h0: BED_H, h1: 0.78, ..bx.inset(0.25) };
                b.boxed(&row, petals, Some(petals), 0.0);
            }
        }
        Thing::Tree => {
            b.boxed(&bx, stone, Some(leaves), 0.0);
            b.tree(mid.0, mid.1, 2.3 + f32::from(seed % 16) * 0.05, seed);
        }
        Thing::Bench => {
            let paint = colour(Surface::Trim, own, 0, seed);
            let legs = colour(Surface::Trim, BLACK, 0, seed);
            b.solid(&TownBox { h0: SEAT - 0.07, h1: SEAT, ..bx }, paint);
            // Its legs under each end, and its back along the side it doesn't face.
            let across = s.face.0.abs() > 0.5;
            let foot = |lo: f32| {
                let l = bx.inset(0.05);
                if across {
                    TownBox { t0: l.t0 + lo, t1: l.t0 + lo + 0.1, h0: 0.0, h1: SEAT - 0.07, ..l }
                } else {
                    TownBox { x0: l.x0 + lo, x1: l.x0 + lo + 0.1, h0: 0.0, h1: SEAT - 0.07, ..l }
                }
            };
            for lo in [0.15, 2.05] {
                b.boxed(&foot(lo), legs, None, 0.0);
            }
            let mut back = TownBox { h0: SEAT + 0.12, h1: SEAT + 0.42, ..bx };
            match (across, s.face.0 + s.face.1 > 0.0) {
                (true, true) => back.x1 = back.x0 + 0.06,
                (true, false) => back.x0 = back.x1 - 0.06,
                (false, true) => back.t1 = back.t0 + 0.06,
                (false, false) => back.t0 = back.t1 - 0.06,
            }
            b.solid(&back, paint);
        }
        Thing::Stall(k) => stall(b, s, own, seed.wrapping_add(k)),
        Thing::Step => b.boxed(&bx, stone, Some(stone), 0.0),
        Thing::Plinth => {
            let white = colour(Surface::Trim, WHITE, 0, seed);
            b.boxed(&bx, white, Some(stone), 0.0);
            // A dark course round its foot and one under its lip.
            let dark = colour(Surface::Trim, 9, 0, seed);
            for (h0, h1, out) in
                [(square::STEP.1, square::STEP.1 + 0.25, 0.05), (bx.h1 - 0.18, bx.h1 + 0.02, 0.12)]
            {
                b.boxed(&TownBox { h0, h1, ..bx.inset(-out) }, dark, Some(dark), 0.0);
            }
            first_argo(b, mid, s.face, bx.h1);
        }
        Thing::Basin => {
            // The rim, and the water in it a hand under it.
            let w = 0.5;
            let r = bx;
            for side in [
                TownBox { x1: r.x0 + w, ..r },
                TownBox { x0: r.x1 - w, ..r },
                TownBox { x0: r.x0 + w, x1: r.x1 - w, t1: r.t0 + w, ..r },
                TownBox { x0: r.x0 + w, x1: r.x1 - w, t0: r.t1 - w, ..r },
            ] {
                b.boxed(&side, stone, Some(stone), 0.0);
            }
            let water = colour(Surface::Water, 0, 0, 0);
            b.flat((r.x0 + w, r.x1 - w), (r.t0 + w, r.t1 - w), r.h1 - 0.14, true, water, |x, t| [x, t]);
        }
        Thing::Pillar => {
            let white = colour(Surface::Trim, WHITE, 0, seed);
            b.boxed(&bx, white, Some(white), 0.0);
            // Two bowls on it, the upper one smaller, water to their brims.
            for (r, h) in [(2.6f32, 1.5f32), (1.6, 2.6)] {
                let bowl = TownBox::new(mid.0 - r, mid.0 + r, mid.1 - r, mid.1 + r, h, h + 0.22);
                b.solid(&bowl, stone);
                let i = bowl.inset(0.15);
                let water = colour(Surface::Water, 0, 0, 0);
                b.flat((i.x0, i.x1), (i.t0, i.t1), h + 0.24, true, water, |x, t| [x, t]);
            }
        }
        Thing::Lawn => {
            b.boxed(&bx, stone, Some(stone), 0.0);
            let i = bx.inset(0.4);
            b.flat((i.x0, i.x1), (i.t0, i.t1), bx.h1 + 0.03, true, leaves, |x, t| [x, t]);
            b.tree(mid.0, mid.1, 4.2, seed);
            for (k, (dx, dt)) in [(-4.4, -4.0), (4.2, -4.4), (-4.0, 4.4), (4.4, 4.0)].into_iter().enumerate()
            {
                b.tree(mid.0 + dx, mid.1 + dt, 1.9, seed.wrapping_add(k as u8 * 53));
            }
        }
    }
}

/// A stall: a counter in the quarter's colour under a striped awning, lit inside, its goods on it and on
/// the shelf behind. Its box faces along the ring.
fn stall(b: &mut Builder, s: &Stand, own: u8, seed: u8) {
    let bx = s.b;
    let white = colour(Surface::Trim, WHITE, 0, seed);
    let dark = colour(Surface::Trim, 9, 0, seed);
    let lit = |paint: u8| colour(Surface::Trim, paint, LIT, seed);
    // `d` in from its front.
    let way = -s.face.1.signum();
    let front = if way > 0.0 { bx.t0 } else { bx.t1 };
    let deep = bx.t1 - bx.t0;
    let part = |(x0, x1): (f32, f32), (d0, d1): (f32, f32), (h0, h1): (f32, f32)| {
        let (a, z) = (front + way * d0, front + way * d1);
        TownBox::new(x0, x1, a.min(z), a.max(z), h0, h1)
    };
    let eaves = STALL_H - 0.5;
    b.solid(&part((bx.x0, bx.x1), (deep - 0.08, deep), (0.0, eaves)), white);
    for x in [(bx.x0, bx.x0 + 0.08), (bx.x1 - 0.08, bx.x1)] {
        b.solid(&part(x, (0.0, deep - 0.08), (0.0, eaves)), white);
    }
    b.solid(&part((bx.x0, bx.x1), (0.0, deep), (eaves, eaves + 0.15)), dark);
    // The board its name's on, over the counter.
    b.solid(&part((bx.x0, bx.x1), (-0.06, 0.06), (eaves, STALL_H)), lit(WHITE));
    let inner = (bx.x0 + 0.08, bx.x1 - 0.08);
    // Inside, its walls under its light.
    let plain = |x: f32, y: f32| [x, y];
    b.wall_x(front + way * (deep - 0.09), inner, (1.0, eaves), -way, lit(WHITE), plain);
    let within = part(inner, (0.0, deep - 0.09), (0.0, eaves));
    for (x, face) in [(inner.0 + 0.01, 1.0), (inner.1 - 0.01, -1.0)] {
        b.wall_t(x, (within.t0, within.t1), (0.0, eaves), face, lit(WHITE), plain);
    }
    b.solid(&part(inner, (0.05, 0.6), (0.0, 1.0)), lit(own));
    b.solid(&part(inner, (-0.05, 0.68), (1.0, 1.06)), dark);
    b.solid(&part(inner, (deep - 0.42, deep - 0.08), (1.45, 1.5)), dark);
    b.solid(
        &part((inner.0 + 0.3, inner.1 - 0.3), (0.9, 1.1), (eaves - 0.08, eaves)),
        colour(Surface::Glow, 0, 0, 0),
    );
    // What's for sale.
    let goods = |k: u32| town::unit(u32::from(seed), k);
    for k in 0..9u32 {
        let x = inner.0 + 0.35 + k as f32 * (inner.1 - inner.0 - 0.7) / 9.0;
        let w = 0.16 + 0.12 * goods(k);
        let paint = [7, 4, 6, 3, WHITE, own][(goods(k + 20) * 6.0) as usize % 6];
        let c = lit(paint);
        let mut put = |g: TownBox| {
            // (Only what shows from over the counter.)
            b.wall_x(if way > 0.0 { g.t0 } else { g.t1 }, (g.x0, g.x1), (g.h0, g.h1), -way, c, plain);
            b.wall_t(g.x0, (g.t0, g.t1), (g.h0, g.h1), -1.0, c, plain);
            b.wall_t(g.x1, (g.t0, g.t1), (g.h0, g.h1), 1.0, c, plain);
            b.flat((g.x0, g.x1), (g.t0, g.t1), g.h1, true, c, plain);
        };
        put(part((x, x + w), (deep - 0.36, deep - 0.14), (1.5, 1.66 + 0.2 * goods(k + 40))));
        if k % 2 == 0 {
            put(part((x, x + 1.5 * w), (0.12, 0.42), (1.06, 1.13 + 0.12 * goods(k + 60))));
        }
    }
    // The awning, out over whoever's at the counter: its top, its underside, its hem.
    let (hem, out) = (0.22, 1.15);
    let (lo, hi) = (eaves - 0.42, eaves - 0.02);
    let (t_in, t_out) = (front - way * 0.05, front - way * out);
    let stripes = colour(Surface::Awning, own, 0, seed);
    let (x0, x1) = (bx.x0 - 0.1, bx.x1 + 0.1);
    let slope = Vec3::new(0.0, -way * (hi - lo), out).normalize();
    let sheet = [[x0, t_in, hi], [x1, t_in, hi], [x1, t_out, lo], [x0, t_out, lo]];
    let uv = [[x0, 0.0], [x1, 0.0], [x1, out], [x0, out]];
    b.quad(sheet, slope.to_array(), uv, stripes);
    b.quad(sheet, (-slope).to_array(), uv, colour(Surface::Awning, own, LIT, seed));
    for face in [-way, way] {
        b.wall_x(t_out, (x0, x1), (lo - hem, lo), face, stripes, |x, y| [x, y]);
    }
}

/// Which palette paint (`bc_model::paint`) a model's vertex shows on the First Argo, and its flags: the
/// colony's Argo's livery, with 01 stencilled where a suit's number goes.
fn suit_paint(slot: u8) -> (u8, u8) {
    /// Segments a to g of the number's two digits, 0 and 1.
    const NUMBER: [u8; 2] = [0x3F, 0x06];
    match slot {
        0 => (paint::CORVUS_BLUE, 0),
        1 => (paint::WHITE, 0),
        2 => (paint::RED, 0),
        3 => (paint::SENSOR_GLASS, BRIGHT),
        96.. => {
            let k = slot - 96;
            let lit = NUMBER[usize::from(k / 7).min(1)] >> (k % 7) & 1 == 1;
            (if lit { paint::WHITE } else { paint::CORVUS_BLUE }, 0)
        }
        80.. => (paint::LENS, 0),
        64.. => (slot - 48, 0),
        48.. => (slot - 48, BRIGHT),
        32.. => (slot - 32, 0),
        16.. => (slot - 16, 0),
        _ => (paint::DARK, 0),
    }
}

/// How the First Argo stands: at ease, looking a little down at the square, its right hand up on the rib.
fn stance(bone: Bone) -> Quat {
    let (x, y, z) = (Quat::from_rotation_x, Quat::from_rotation_y, Quat::from_rotation_z);
    match bone {
        Bone::Chest => y(0.08),
        Bone::Head => y(0.1) * x(0.16),
        Bone::ShoulderR => z(-0.25),
        Bone::UpperArmR => z(-0.75) * x(-0.35),
        Bone::ForearmR => x(-1.75),
        Bone::UpperArmL => z(0.2) * x(0.06),
        Bone::ForearmL => x(-0.22),
        _ => Hold::Rest.turn(bone),
    }
}

/// How far the First Argo is turned from square on towards the boulevard, rad.
const TURNED: f32 = 0.3;

/// How far under a suit's origin its soles are, m.
fn sole() -> f32 {
    bc_model::ik::ANKLE_TO_SOLE - Bone::FootL.def().joint.y
}

/// The First Argo as it stands, in a suit's own frame, and where the rib is in its right hand.
struct Posed {
    mesh: PieceMesh,
    held: Vec3,
}

/// Posed once: building a suit is too long for a frame of the town's streaming.
static POSED: OnceLock<Posed> = OnceLock::new();

/// Poses the First Argo from the Argo's two models, before the town's drawn (the client builds every
/// frame's at start-up).
pub fn pose_first_argo(near: &Model, far: &Model) {
    POSED.get_or_init(|| posed(near, far));
}

/// The bones that show their bevels from the square: its head, its chest and its arms. The rest is the
/// far model's, at a third of the triangles.
fn fine(bone: Bone) -> bool {
    use Bone::*;
    matches!(
        bone,
        Head | Chest | ShoulderL | UpperArmL | ForearmL | HandL | ShoulderR | UpperArmR | ForearmR | HandR
    )
}

fn posed(model: &Model, far: &Model) -> Posed {
    let mut at = [(Vec3::ZERO, Quat::IDENTITY); BONES];
    for bone in rig::ALL {
        let (p, q) = bone.def().parent.map_or((Vec3::ZERO, Quat::IDENTITY), |p| at[p.index()]);
        at[bone.index()] = (p + q * bone.rest(), q * stance(bone));
    }
    // Its right hand turned to close round the rib, which stands upright, as its left does on a saber.
    let (grip, hilt) = model.sockets.saber;
    let (grip, hilt) = (rig::mirror(grip), rig::mirror(hilt));
    let hand = &mut at[Bone::HandR.index()];
    hand.1 = Quat::from_rotation_arc((hand.1 * hilt).normalize(), Vec3::Y) * hand.1;
    let held = hand.0 + hand.1 * grip;
    let mut mesh = PieceMesh::default();
    for bone in rig::ALL {
        if bone == Bone::Weapon {
            continue;
        }
        let from = if fine(bone) { model } else { far };
        let Some(m) = &from.bones[bone.index()] else { continue };
        let (p, q) = at[bone.index()];
        let base = mesh.positions.len() as u32;
        for ((v, n), c) in m.positions.iter().zip(&m.normals).zip(&m.colors) {
            let (paint, mut flags) = suit_paint((c[0] * 255.0).round() as u8);
            if c[1] > 0.5 {
                flags |= BEVEL;
            }
            let at = p + q * Vec3::from(*v);
            mesh.positions.push(at.to_array());
            mesh.normals.push((q * Vec3::from(*n)).to_array());
            mesh.uvs.push([0.0, sole() + at.y]);
            mesh.colors.push(colour(Surface::Suit, paint, flags, (c[3] * 255.0).round() as u8));
        }
        mesh.indices.extend(m.indices.iter().map(|i| base + i));
    }
    Posed { mesh, held }
}

/// The First Argo at `(x, t)`, its soles `h` up, facing the way `face` and a little towards the
/// boulevard; and the first of the ring's ribs, stood on the step beside it in its right hand.
fn first_argo(b: &mut Builder, (x, t): (f32, f32), face: (f32, f32), h: f32) {
    let Posed { mesh, held } = POSED.get_or_init(|| {
        let [near, far] = [Lod::Near, Lod::Far].map(|lod| bc_model::build(FrameId::Argo, lod));
        posed(&near, &far)
    });
    let dt = t - b.t0;
    let (upward, on) = (up(dt), along(dt));
    // The suit's frame in the mesh's: its front (+z), up (+y), and x across them.
    let ahead = Vec3::X * face.0 + on * face.1;
    let side = upward.cross(ahead);
    // (Towards the boulevard, which is the way of x 0.)
    let turn = TURNED * if side.x * x < 0.0 { 1.0 } else { -1.0 };
    let frame = Quat::from_mat3(&Mat3::from_cols(side, upward, ahead)) * Quat::from_rotation_y(turn);
    let sole = sole();
    let foot = bend(x, dt, h + sole);
    let base = b.mesh.positions.len() as u32;
    b.mesh.positions.extend(mesh.positions.iter().map(|p| (foot + frame * Vec3::from(*p)).to_array()));
    b.mesh.normals.extend(mesh.normals.iter().map(|n| (frame * Vec3::from(*n)).to_array()));
    b.mesh.uvs.extend_from_slice(&mesh.uvs);
    b.mesh.colors.extend_from_slice(&mesh.colors);
    b.mesh.indices.extend(mesh.indices.iter().map(|i| base + i));
    // The rib: an I of three plates, orange primer with bare ends.
    let rib =
        |b: &mut Builder, (x0, x1): (f32, f32), (z0, z1): (f32, f32), (y0, y1): (f32, f32), paint: u8| {
            let c = colour(Surface::Trim, paint, 0, 0);
            let (mid, half) = (
                held.with_y(0.0) + Vec3::new(0.5 * (x0 + x1), 0.5 * (y0 + y1), 0.5 * (z0 + z1)),
                0.5 * Vec3::new(x1 - x0, y1 - y0, z1 - z0),
            );
            for k in 0..6 {
                let n = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z][k];
                let (s, r) = (n.yzx(), n.zxy());
                let base = b.mesh.positions.len() as u32;
                for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    b.mesh.positions.push((foot + frame * (mid + (n + s * i + r * j) * half)).to_array());
                    b.mesh.normals.push((frame * n).to_array());
                    b.mesh.uvs.push([0.0, 0.0]);
                    b.mesh.colors.push(c);
                }
                let flip = s.cross(r).dot(n) < 0.0;
                let order: [u32; 6] = if flip { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] };
                b.mesh.indices.extend(order.map(|i| base + i));
            }
        };
    let (lo, hi) = (-sole, 13.5);
    for (y, paint) in [((lo, lo + 1.2), STONE), ((lo + 1.2, hi - 1.2), ORANGE), ((hi - 1.2, hi), STONE)] {
        rib(b, (-0.5, 0.5), (0.34, 0.5), y, paint);
        rib(b, (-0.5, 0.5), (-0.5, -0.34), y, paint);
        rib(b, (-0.08, 0.08), (-0.34, 0.34), y, paint);
    }
}

/// The gate's name set in the floor of each block of its square: its middle in the block's measure (read
/// from the avenue, looking in), and its letters' height, m.
const NAME_AT: (f32, f32) = (15.0, 4.6);
const NAME_H: f32 = 2.2;

/// The front cab's post by each side of each lift: where it stands (`t` as `street::cab` has it).
fn cabs_posts() -> impl Iterator<Item = (f32, f32)> {
    (0..u32::from(town::LIFTS)).flat_map(|k| {
        [false, true].into_iter().filter_map(move |aft| {
            let front = street::cab(aft, k * street::CABS + street::CABS - 1)?;
            let on = if aft { CABS_PAST } else { -CABS_PAST };
            Some((if aft { CABS_X } else { -CABS_X }, town::wrap(front.t + on)))
        })
    })
}

/// The posts that say CABS in the cell from `t0`, a cell long.
pub(crate) fn cabs(b: &mut Builder, cell: u16, paint: u8) {
    for (x, t) in cabs_posts().filter(|(_, t)| town::cell_at(*t) == cell) {
        let post = colour(Surface::Trim, 9, 0, 0);
        b.solid(&TownBox::new(x - 0.07, x + 0.07, t - 0.07, t + 0.07, 0.0, 3.4), post);
        let board = TownBox::new(x - 1.0, x + 1.0, t - 0.1, t + 0.1, 2.55, 3.3);
        b.solid(&board, colour(Surface::Trim, WHITE, 0, 0));
        // (Under the word, the quarter's line.)
        let line = TownBox { h0: 2.55, h1: 2.68, ..board.inset(-0.01) };
        b.solid(&line, colour(Surface::Trim, quarter(paint), 0, 0));
    }
}

/// What stands on the square (or by it) in cell `cell` thin enough to walk round: its lamps' posts, its
/// banners' poles, and the posts that say CABS, `(x, t)`.
pub(crate) fn posts(cell: u16) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = cabs_posts().filter(|(_, t)| town::cell_at(*t) == cell).collect();
    for column in [town::BOULEVARD_COLUMNS.0, town::BOULEVARD_COLUMNS.1] {
        if let Some(p) = Plan::of(BlockId::new(cell, column)) {
            out.extend(LAMPS.iter().chain(&BANNERS).map(|(u, v)| p.at(*u, *v)));
        }
    }
    out
}

/// The signs on the square in cell `cell`, in the frame upright at `frame` round the ring: the stalls'
/// boards, the First Argo's plinth, and CABS on both sides of its post.
pub(crate) fn signs(cell: u16, frame: f32, signs: &mut Vec<Sign>) {
    let put = |signs: &mut Vec<Sign>,
               text: &'static str,
               (x, t, h): (f32, f32, f32),
               face: f32,
               height: f32,
               ink: u8| {
        let dt = t - frame;
        signs.push(Sign {
            text: text.into(),
            at: bend(x, dt, h),
            normal: along(dt) * face,
            up: up(dt),
            height,
            ink,
        });
    };
    for column in [town::BOULEVARD_COLUMNS.0, town::BOULEVARD_COLUMNS.1] {
        let id = BlockId::new(cell, column);
        if let Some(p) = Plan::of(id) {
            // (The lift's: at its cell's start, or its end, where the next district starts.)
            let (x, t) = p.at(NAME_AT.0, NAME_AT.1);
            let district = cell / town::CELLS_PER_DISTRICT + u16::from(p.round < 0.0);
            let dt = t - frame;
            signs.push(Sign {
                text: town::lift_name(district / 2).to_uppercase().into(),
                at: bend(x, dt, 0.03),
                normal: up(dt),
                up: along(dt) * p.round,
                height: NAME_H,
                ink: 9,
            });
        }
        let first = town::mix(u32::from(cell), u32::from(column), 0x57_A1) as usize % STALLS.len();
        square::each_thing(id, &mut |s| {
            let x = 0.5 * (s.b.x0 + s.b.x1);
            let front = |out: f32| if s.face.1 < 0.0 { s.b.t0 - out } else { s.b.t1 + out };
            match s.thing {
                // (Three along the list, so no two of a block's sell the same.)
                Thing::Stall(k) => {
                    let name = STALLS[(first + 3 * usize::from(k)) % STALLS.len()];
                    put(signs, name, (x, front(0.08), STALL_H - 0.24), s.face.1, 0.32, crate::station::DARK);
                }
                Thing::Plinth => {
                    put(signs, "THE FIRST ARGO", (x, front(0.02), 1.25), s.face.1, 0.5, crate::station::DARK);
                    put(
                        signs,
                        "SET THE FIRST RIB",
                        (x, front(0.02), 0.84),
                        s.face.1,
                        0.24,
                        crate::station::DARK,
                    );
                }
                _ => {}
            }
        });
    }
    for (x, t) in cabs_posts().filter(|(_, t)| town::cell_at(*t) == cell) {
        for face in [-1.0, 1.0] {
            put(signs, "CABS", (x, t + face * 0.12, 2.98), face, 0.46, crate::station::DARK);
        }
    }
}
