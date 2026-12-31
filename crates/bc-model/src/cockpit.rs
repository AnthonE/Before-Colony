//! The cockpit, as the pilot sees it from the seat: an open canopy, the world the whole width of the
//! view, over one low dash (`docs/UI.md`, "The HUD in a suit"). The radar's sphere sits in the hump in
//! the dash's middle with the speed and the G either side of it, the suit's screen runs along the left
//! wing and its arms' along the right; a rail across the top says what to do. Two slim struts and the
//! rail are all there is of the frame above the dash. It's built in the camera's own space (the eye at the
//! origin, looking along −z, up +y, right +x), so the client hangs it on the camera and it turns with
//! the view.
//!
//! It's laid out on the view it's seen in, [`VIEW`] px at [`FOV`] degrees ([`px`]), and the client keeps it
//! there whatever the camera's (`cockpit::drive_cockpit`). Everything sits outside a clear box round the
//! crosshair ([`CLEAR_YAW`] × [`CLEAR_PITCH`]). The screens' faces are [`Screen`]s: quads the client
//! paints with its instruments, each a region of one shared texture.
//!
//! Its look is the HUD's: dark gunmetal, the screens dark glass let into it, and the suit's own light in
//! thin lines (its eye colour, `Paint::Eye`) along the dash's edge and round the radar.

use glam::{Affine3A, Mat3, Quat, Vec2, Vec3};

use crate::kit::{Builder, MeshData, Paint};
use crate::paint;

/// Half-angles (radians) of the box round the crosshair that nothing of the cockpit enters.
pub const CLEAR_YAW: f32 = 0.40;
pub const CLEAR_PITCH: f32 = 0.30;
/// The nearest the cockpit comes to the eye (m): beyond the camera's near plane.
pub const NEAREST: f32 = 0.9;
/// The view it's laid out in: its size (px), and its field of view up and down (degrees).
pub const VIEW: Vec2 = Vec2::new(1_600.0, 900.0);
pub const FOV: f32 = 70.0;
/// How far down the view the dash's wings begin at their highest, and the rail ends, as shares of its
/// height: what's drawn over the world keeps between them.
pub const DASH_TOP: f32 = 0.81;
pub const RAIL_FOOT: f32 = 0.068;
/// The screens' shared texture, in pixels: the rail across the top (1280 × 128), the two wings' under
/// it (1280 × 256 each), then the speed's and the G's (160 × 128). Each screen has its region's shape,
/// so what's drawn on it isn't stretched.
pub const TEXTURE: [u32; 2] = [1_280, 768];

/// What a screen shows (the client lays its instruments out by this).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// What to do, across the top; under it the Orrery's word, or the law's.
    Rail,
    /// The suit: its silhouette, what's hurt, its gauges (the left wing).
    Suit,
    /// Its arms, and the target or the hold (the right wing).
    Arms,
    /// How fast (left of the radar), and how hard on the pilot (right of it).
    Speed,
    G,
}

impl Show {
    pub const ALL: [Show; 5] = [Show::Rail, Show::Suit, Show::Arms, Show::Speed, Show::G];
}

/// A screen's face: where it is, which way it faces (its local +z toward the eye), its size (m)
/// and the region of the shared screen texture it shows (u0, v0, u1, v1).
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub show: Show,
    pub centre: Vec3,
    pub rotation: Quat,
    pub size: Vec2,
    pub region: [f32; 4],
}

/// The radar: a sphere at the bottom of the view, in its bezel.
#[derive(Clone, Copy, Debug)]
pub struct Radar {
    pub centre: Vec3,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub struct Cockpit {
    pub shell: MeshData,
    pub screens: Vec<Screen>,
    pub radar: Radar,
    /// Where the screens' glow lights the cockpit from.
    pub light: Vec3,
}

/// The way from the eye through the view's pixel (`x`, `y`): one metre ahead along −z.
pub fn px(x: f32, y: f32) -> Vec3 {
    let k = (FOV * 0.5).to_radians().tan() / (VIEW.y * 0.5);
    Vec3::new((x - VIEW.x * 0.5) * k, (VIEW.y * 0.5 - y) * k, -1.0)
}

/// A flat piece of the dash: its frame (local +z out of its face, toward the eye).
#[derive(Clone, Copy)]
struct Face(Affine3A);

impl Face {
    /// Through the view's pixel (`x`, `y`) at `depth` m, facing the pilot squarely: in the view its uprights
    /// stand upright and its lines rise `slope` (radians) to the right, so what's written on it reads
    /// straight.
    fn at(x: f32, y: f32, depth: f32, slope: f32) -> Self {
        let d = px(x, y);
        let right = Vec3::new(slope.cos(), slope.sin(), 0.0);
        let up = (Vec3::Y - d * (right.y / d.dot(right).abs().max(1e-6) * d.dot(right).signum())).normalize();
        Self(Affine3A::from_mat3_translation(Mat3::from_cols(right, up, right.cross(up)), d * depth))
    }

    /// Where the pixel (`x`, `y`) falls on it (its own x and y, m).
    fn on(&self, x: f32, y: f32) -> Vec2 {
        let inv = self.0.inverse();
        let (o, d) = (inv.transform_point3(Vec3::ZERO), inv.transform_vector3(px(x, y)));
        (o - d * (o.z / d.z)).truncate()
    }

    fn outline(&self, at: &[(f32, f32)]) -> Vec<Vec2> {
        at.iter().map(|&(x, y)| self.on(x, y)).collect()
    }

    /// `p` on it, `out` m proud.
    fn place(&self, p: Vec2, out: f32) -> Affine3A {
        self.0 * Affine3A::from_translation(p.extend(out))
    }

    /// The screen centred on the pixel (`x`, `y`), `w` m wide, showing `region` (px of [`TEXTURE`]).
    fn screen(&self, show: Show, x: f32, y: f32, w: f32, region: [f32; 4]) -> Screen {
        let (tw, th) = (TEXTURE[0] as f32, TEXTURE[1] as f32);
        let [x0, y0, x1, y1] = region;
        let (_, rotation, centre) = self.place(self.on(x, y), PROUD).to_scale_rotation_translation();
        Screen {
            show,
            centre,
            rotation,
            size: Vec2::new(w, w * (y1 - y0) / (x1 - x0)),
            region: [x0 / tw, y0 / th, x1 / tw, y1 / th],
        }
    }
}

/// How thick the dash's plates are, and how far off their middle its screens stand (m).
const PLATE: f32 = 0.05;
const PROUD: f32 = PLATE * 0.5 + 0.004;

/// The dash's hump, its wings (`side` −1 the left, 1 the right), rising outward, and the rail's housing.
fn hump() -> Face {
    Face::at(800.0, 800.0, 1.22, 0.0)
}
fn wing(side: f32) -> Face {
    Face::at(800.0 + side * 518.0, 816.0, 1.22, side * 3.6f32.to_radians())
}
fn rail() -> Face {
    Face::at(800.0, 27.0, 1.45, 0.0)
}

/// The screens' faces alone (what the client lays its instruments out by), without building
/// the shell.
pub fn build_screens() -> Vec<Screen> {
    let hump = hump();
    vec![
        rail().screen(Show::Rail, 800.0, 37.0, 1.02, [0.0, 0.0, 1_280.0, 128.0]),
        wing(-1.0).screen(Show::Suit, 296.0, 812.0, 0.96, [0.0, 128.0, 1_280.0, 384.0]),
        wing(1.0).screen(Show::Arms, 1_304.0, 812.0, 0.96, [0.0, 384.0, 1_280.0, 640.0]),
        hump.screen(Show::Speed, 645.0, 796.0, 0.19, [0.0, 640.0, 160.0, 768.0]),
        hump.screen(Show::G, 955.0, 796.0, 0.19, [160.0, 640.0, 320.0, 768.0]),
    ]
}

/// Builds the cockpit.
pub fn build() -> Cockpit {
    let mut b = Builder::default();
    let frame = Paint::Fixed(paint::DARK);
    let metal = Paint::Metal(paint::GUNMETAL);
    // The suit's own light, in thin lines, and the dimmer seams.
    let light = Paint::Eye;
    let seam = Paint::Glow(paint::DARK);
    // A bar from pixel to pixel at `depth` m, `w` across and `d` deep, `out` m nearer the eye.
    let bar = |b: &mut Builder, from: (f32, f32), to: (f32, f32), depth: f32, size: Vec2, paint, out: f32| {
        let (p, q) = (px(from.0, from.1) * depth, px(to.0, to.1) * depth);
        let y = (q - p).normalize();
        let z = (-(p + q) - y * y.dot(-(p + q))).normalize();
        let xf = Affine3A::from_mat3_translation(Mat3::from_cols(y.cross(z), y, z), (p + q) * 0.5 + z * out);
        b.cube(Vec3::new(size.x, (q - p).length(), size.y), size.x.min(size.y) * 0.2, paint, xf);
    };
    // The canopy: a strut each side, leaning out from the rail to the dash's ends, a seam of light down it.
    b.seed = 0.3;
    for side in [-1.0f32, 1.0] {
        let x = |x: f32| 800.0 + side * x;
        let (top, foot) = ((x(520.0), -120.0), (x(960.0), 735.0));
        bar(&mut b, top, foot, 1.6, Vec2::new(0.075, 0.09), metal, 0.0);
        bar(&mut b, top, foot, 1.6, Vec2::new(0.006, 0.004), seam, 0.047);
    }
    bar(&mut b, (0.0, -14.0), (1_600.0, -14.0), 1.6, Vec2::new(0.07, 0.09), metal, 0.0);
    // The rail's housing.
    b.seed = 0.45;
    let r = rail();
    let housing = [(516.0, -40.0), (1_084.0, -40.0), (1_052.0, 52.0), (548.0, 52.0)];
    b.extrude(&r.outline(&housing), PLATE, frame, r.0);
    // The dash: a wing each side, on past the view's edge, and the hump over them, an edge of metal along
    // their tops and a line of the suit's light under it.
    let edge = |b: &mut Builder, f: &Face, at: &[(f32, f32)]| {
        for w in at.windows(2) {
            let (p, q) = (f.on(w[0].0, w[0].1), f.on(w[1].0, w[1].1));
            let (mid, along) = ((p + q) * 0.5, q - p);
            let turn = Affine3A::from_rotation_z(along.y.atan2(along.x));
            let l = along.length();
            b.cube(Vec3::new(l + 0.01, 0.02, PLATE + 0.02), 0.004, metal, f.place(mid, 0.0) * turn);
            let under =
                f.place(mid, PLATE * 0.5 + 0.006) * turn * Affine3A::from_translation(Vec3::Y * -0.016);
            b.cube(Vec3::new(l, 0.0016, 0.002), 0.0, light, under);
        }
    };
    for side in [-1.0f32, 1.0] {
        b.seed = 0.6 + 0.1 * side;
        let f = wing(side);
        let x = |x: f32| 800.0 + side * x;
        let top = [(x(264.0), 766.0), (x(800.0), 732.0), (x(1_500.0), 688.0)];
        let mut plate = top.to_vec();
        plate.extend([(x(1_500.0), 1_020.0), (x(264.0), 1_020.0)]);
        b.extrude(&f.outline(&plate), PLATE, frame, f.0);
        edge(&mut b, &f, &top);
    }
    b.seed = 0.8;
    let h = hump();
    let top =
        [(540.0, 766.0), (588.0, 716.0), (632.0, 700.0), (968.0, 700.0), (1_012.0, 716.0), (1_060.0, 766.0)];
    let mut plate = top.to_vec();
    plate.extend([(1_062.0, 1_020.0), (538.0, 1_020.0)]);
    b.extrude(&h.outline(&plate), PLATE, frame, h.0);
    edge(&mut b, &h, &top);
    // The radar's bezel, let into the hump, ticked round, its quarters lit.
    let radius = 0.135;
    let centre = h.on(800.0, 798.0);
    let bezel = h.place(centre, 0.0);
    let radar = Radar { centre: bezel.transform_point3(Vec3::Z * 0.05), radius };
    b.lathe(
        &[(radius + 0.004, 0.0), (radius + 0.004, 0.04), (radius + 0.026, 0.034), (radius + 0.03, 0.0)],
        48,
        metal,
        bezel * Affine3A::from_rotation_x(std::f32::consts::FRAC_PI_2),
    );
    for k in 0..24 {
        let a = k as f32 * std::f32::consts::TAU / 24.0;
        let quarter = k % 6 == 0;
        let at = Vec3::new(a.cos() * (radius + 0.015), a.sin() * (radius + 0.015), 0.04);
        b.cube(
            Vec3::new(if quarter { 0.02 } else { 0.01 }, 0.004, 0.004),
            0.0,
            if quarter { light } else { seam },
            bezel * Affine3A::from_translation(at) * Affine3A::from_rotation_z(a),
        );
    }
    crate::ao::bake(std::slice::from_mut(&mut b), &[Vec3::ZERO]);
    Cockpit { shell: b.finish(), screens: build_screens(), radar, light: Vec3::new(0.0, -0.1, -0.55) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where `p` is in the view it's laid out in, px.
    fn seen(p: Vec3) -> Vec2 {
        let k = VIEW.y * 0.5 / (FOV * 0.5).to_radians().tan();
        Vec2::new(VIEW.x * 0.5 + p.x / -p.z * k, VIEW.y * 0.5 - p.y / -p.z * k)
    }

    fn corners(s: &Screen) -> [Vec2; 4] {
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
            .map(|(x, y)| seen(s.centre + s.rotation * Vec3::new(x * s.size.x, y * s.size.y, 0.0)))
    }

    #[test]
    fn the_crosshair_stays_clear() {
        let c = build();
        for p in c.shell.positions.iter().map(|p| Vec3::from(*p)) {
            let d = p.normalize();
            let yaw = d.x.atan2(-d.z).abs();
            let pitch = d.y.asin().abs();
            assert!(p.length() >= NEAREST, "the cockpit comes {:.2} m from the eye", p.length());
            assert!(
                yaw >= CLEAR_YAW || pitch >= CLEAR_PITCH,
                "the cockpit reaches into the view round the crosshair at yaw {yaw:.2}, pitch {pitch:.2} ({p})"
            );
        }
        let r = c.radar.centre.normalize();
        assert!(r.y.asin().abs() - (c.radar.radius / c.radar.centre.length()) >= CLEAR_PITCH);
    }

    #[test]
    fn the_world_has_the_whole_width_of_the_view() {
        // Nothing but the struts between the rail and the dash.
        let c = build();
        let (top, foot) = (RAIL_FOOT * VIEW.y, 0.76 * VIEW.y);
        for s in c.shell.positions.iter().map(|p| seen(Vec3::from(*p))) {
            let clear = (s.x - VIEW.x * 0.5).abs() < 540.0 && s.y > top && s.y < foot;
            assert!(!clear, "the frame's in the view at {s}");
        }
    }

    #[test]
    fn the_screens_are_whole_in_the_view_and_read_straight() {
        for s in build_screens() {
            println!("{:?}: {:?}", s.show, corners(&s).map(|p| p.round().to_array()));
            for p in corners(&s) {
                assert!(
                    p.x > 4.0 && p.x < VIEW.x - 4.0 && p.y > 1.0 && p.y < VIEW.y - 4.0,
                    "{:?} at {p}",
                    s.show
                );
            }
            // Its uprights stand upright, so what's written on it does.
            let [a, b, c, d] = corners(&s);
            assert!((a.x - d.x).abs() < 6.0 && (b.x - c.x).abs() < 6.0, "{:?} leans", s.show);
            assert!((s.rotation * Vec3::Z).z > 0.9, "{:?} faces away", s.show);
        }
    }

    #[test]
    fn the_screens_share_one_texture_without_overlapping() {
        let c = build();
        assert_eq!(c.screens.iter().map(|s| s.show).collect::<Vec<_>>(), Show::ALL);
        assert!(c.shell.indices.len() / 3 < 6_000);
        for (i, s) in c.screens.iter().enumerate() {
            let px = [
                (s.region[2] - s.region[0]) * TEXTURE[0] as f32,
                (s.region[3] - s.region[1]) * TEXTURE[1] as f32,
            ];
            assert!((px[0] / px[1] - s.size.x / s.size.y).abs() < 0.01, "{:?} is stretched", s.show);
            assert!(s.region.iter().all(|v| (0.0..=1.0).contains(v)));
            for o in &c.screens[..i] {
                let (a, b) = (s.region, o.region);
                let apart = a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
                assert!(apart, "{:?} is on {:?}'s", s.show, o.show);
            }
        }
    }
}
