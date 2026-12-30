//! A hangar bay in the colony's docking hub, where a pilot walks on foot: its solid geometry (what
//! the walker collides with, and what the browser draws), the places a pilot can use (the
//! fabricator, the stores, the exchange terminal, the suit's maintenance console, the cockpit,
//! the airlock), and routes between them for anyone who'd rather be walked there.
//!
//! The bay hangs in the hub's spin ring, at 0.7 g. The suit stands in the middle, in its gantry,
//! facing the bay doors it launches through; a catwalk crosses in front of its chest at the
//! cockpit hatch, reached by the stairs along the left wall. Metres: x right (looking at the bay
//! doors), y up, z from the bay doors back; the floor's centre is the origin.
//!
//! The airlock leads out onto Bay Row (`base`) and, by a spoke's lift, down to the ring's town.

use glam::Vec3;

use crate::station::Sign;

/// What a solid box is, for drawing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Floor,
    Ceiling,
    Wall,
    /// The bay doors (they open for a launch) and the airlock's door.
    BayDoor,
    AirlockDoor,
    Catwalk,
    Stair,
    Rail,
    Pillar,
    /// The fabricator's bulk, and the stores' racks.
    Machine,
    Rack,
    /// A terminal's console.
    Console,
    Crate,
    /// Where the suit stands (drawn as the suit itself, not a box).
    Suit,
}

/// An axis-aligned solid box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub min: Vec3,
    pub max: Vec3,
    pub look: Look,
}

impl Block {
    const fn new(min: [f32; 3], max: [f32; 3], look: Look) -> Self {
        Self { min: Vec3::new(min[0], min[1], min[2]), max: Vec3::new(max[0], max[1], max[2]), look }
    }

    pub fn centre(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }
}

/// A place in the bay the pilot can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    /// Build: ore into materials, materials into parts and weapons.
    Fabricator,
    /// What's on the shelves.
    Stores,
    /// The Colony Exchange.
    Exchange,
    /// The suit's maintenance console: fit, strip, repair.
    Suit,
    /// Board the suit, and launch.
    Cockpit,
    /// The personnel airlock, out to the concourse.
    Airlock,
}

impl Spot {
    pub const ALL: [Spot; 6] =
        [Spot::Fabricator, Spot::Stores, Spot::Exchange, Spot::Suit, Spot::Cockpit, Spot::Airlock];

    pub fn name(self) -> &'static str {
        match self {
            Spot::Fabricator => "FABRICATOR",
            Spot::Stores => "STORES",
            Spot::Exchange => "COLONY EXCHANGE",
            Spot::Suit => "SUIT MAINTENANCE",
            Spot::Cockpit => "COCKPIT",
            Spot::Airlock => "AIRLOCK",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Spot::Fabricator => "fabricator",
            Spot::Stores => "stores",
            Spot::Exchange => "exchange",
            Spot::Suit => "suit",
            Spot::Cockpit => "cockpit",
            Spot::Airlock => "airlock",
        }
    }

    pub fn from_slug(s: &str) -> Option<Spot> {
        Self::ALL.into_iter().find(|p| p.slug() == s)
    }

    /// Where a pilot stands to use it (on the floor, or the catwalk), and which way they face.
    pub fn stand(self) -> (Vec3, Vec3) {
        match self {
            Spot::Fabricator => (Vec3::new(11.6, 0.0, 8.0), Vec3::X),
            Spot::Stores => (Vec3::new(13.8, 0.0, -12.0), Vec3::X),
            Spot::Exchange => (Vec3::new(-14.5, 0.0, -21.4), -Vec3::Z),
            Spot::Suit => (Vec3::new(6.5, 0.0, -3.0), Vec3::Z),
            Spot::Cockpit => (Vec3::new(0.0, CATWALK_Y, 2.0), Vec3::Z),
            Spot::Airlock => (Vec3::new(-15.4, 0.0, -20.0), -Vec3::X),
        }
    }

    /// Where it is (what a pilot looks at to use it).
    pub fn at(self) -> Vec3 {
        match self {
            Spot::Fabricator => Vec3::new(13.1, 1.3, 8.0),
            Spot::Stores => Vec3::new(15.4, 1.3, -12.0),
            Spot::Exchange => Vec3::new(-14.5, 1.3, -22.7),
            Spot::Suit => Vec3::new(6.5, 1.3, -1.2),
            Spot::Cockpit => HATCH,
            Spot::Airlock => Vec3::new(-16.9, 1.5, -20.0),
        }
    }
}

/// The bay's extent: x ±17, z ±24, 30 m high.
pub const HALF_WIDTH: f32 = 17.0;
pub const HALF_LENGTH: f32 = 24.0;
pub const HEIGHT: f32 = 30.0;
/// The bay doors' opening: x ±12, 26 m high, in the front wall (z = −24).
pub const DOOR_HALF_WIDTH: f32 = 12.0;
pub const DOOR_HEIGHT: f32 = 26.0;
/// The catwalk's floor.
pub const CATWALK_Y: f32 = 11.4;
/// The gantry's pillars reach this high.
pub const GANTRY_TOP: f32 = 24.0;
/// Where the suit stands: its origin (the torso) above the floor, facing the bay doors (−z).
pub const SUIT_AT: Vec3 = Vec3::new(0.0, 9.6, 6.0);
/// The cockpit hatch, in the front of the suit's chest.
pub const HATCH: Vec3 = Vec3::new(0.0, 12.6, 3.7);
/// Gravity on the hub's drum, where the bays are, m/s² (0.4 g).
pub const GRAVITY: f32 = 3.92;
/// Where a pilot comes in: just inside the airlock, facing the suit.
pub const SPAWN: Vec3 = Vec3::new(-15.4, 0.0, -20.0);

/// The stairs: 38 steps of 0.3 m, 0.4 m deep, climbing along the left wall towards the catwalk.
pub const STEPS: usize = 38;
const STEP_RISE: f32 = 0.3;
const STEP_RUN: f32 = 0.4;
const STAIR_X: [f32; 2] = [-16.6, -13.4];
const STAIR_Z0: f32 = -14.6;
const CATWALK_Z: [f32; 2] = [0.6, 3.2];

/// What marks the way to `spot` in the view of a pilot whose feet are at `feet`: where it hangs, in the
/// bay's own frame, and its words. The cockpit's, from the deck, is the foot of the stairs up to it.
pub fn mark(spot: Spot, feet: Vec3) -> (Vec3, &'static str) {
    if spot == Spot::Cockpit && feet.y < STEP_RISE * 0.5 {
        let foot = Vec3::new(0.5 * (STAIR_X[0] + STAIR_X[1]), 2.2, STAIR_Z0);
        return (foot, "COCKPIT · UP THE STAIRS");
    }
    let h = match spot {
        Spot::Cockpit => HATCH.y + 1.0,
        // (Over their boards.)
        Spot::Airlock => AIRLOCK_BOARD_Y + 0.35,
        _ => BOARD_Y + 0.35,
    };
    (spot.at().with_y(h), spot.name())
}

/// How high the boards over the terminals hang (their middles), and the one over the airlock's door; and
/// how tall each and its letters are, m.
const BOARD_Y: f32 = 2.45;
const AIRLOCK_BOARD_Y: f32 = 3.75;
const BOARD: (f32, f32) = (0.46, 0.3);

/// A board in the bay with a name on it: its plate's middle and size, and the sign on its face.
#[derive(Clone, Debug)]
pub struct Board {
    pub at: Vec3,
    pub size: Vec3,
    pub sign: Sign,
}

/// The bay's boards: a name over each terminal, COCKPIT over the foot of the stairs up to it, and what's
/// out of the airlock over its door.
pub fn boards() -> Vec<Board> {
    let board = |text: &'static str, at: Vec3, normal: Vec3| {
        let (wide, thick) = (0.24 * text.len() as f32 + 0.3, 0.06);
        let (x, z) = if normal.x == 0.0 { (wide, thick) } else { (thick, wide) };
        let size = Vec3::new(x, BOARD.0, z);
        let sign = Sign {
            text: text.into(),
            at: at + normal * 0.035,
            normal,
            up: Vec3::Y,
            height: BOARD.1,
            ink: crate::station::DARK,
        };
        Board { at, size, sign }
    };
    let mut out = Vec::new();
    for (spot, text) in [
        (Spot::Suit, "SUIT"),
        (Spot::Stores, "STORES"),
        (Spot::Exchange, "EXCHANGE"),
        (Spot::Fabricator, "FABRICATOR"),
    ] {
        let (_, facing) = spot.stand();
        out.push(board(text, (spot.at() + facing * 0.15).with_y(BOARD_Y), -facing));
    }
    // (Over the stairs' foot, on a post either side of them.)
    let over = board("COCKPIT", Vec3::new(0.5 * (STAIR_X[0] + STAIR_X[1]), 3.4, STAIR_Z0 - 0.1), Vec3::NEG_Z);
    out.push(Board { size: Vec3::new(STAIR_X[1] - STAIR_X[0], over.size.y, over.size.z), ..over });
    out.push(board("BAY ROW AND TOWN", Vec3::new(-HALF_WIDTH + 0.05, AIRLOCK_BOARD_Y, -20.0), Vec3::X));
    out
}

/// A bay: every solid block, in a fixed order (the doors first).
#[derive(Clone, Debug)]
pub struct Layout {
    pub blocks: Vec<Block>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}

impl Layout {
    pub fn new() -> Self {
        use Look::*;
        let (w, l, h) = (HALF_WIDTH, HALF_LENGTH, HEIGHT);
        let t = 1.0;
        let mut b = vec![
            // The bay doors, and the wall round them.
            Block::new([-DOOR_HALF_WIDTH, 0.0, -l - t], [DOOR_HALF_WIDTH, DOOR_HEIGHT, -l], BayDoor),
            Block::new([-w, 0.0, -l - t], [-DOOR_HALF_WIDTH, h, -l], Wall),
            Block::new([DOOR_HALF_WIDTH, 0.0, -l - t], [w, h, -l], Wall),
            Block::new([-DOOR_HALF_WIDTH, DOOR_HEIGHT, -l - t], [DOOR_HALF_WIDTH, h, -l], Wall),
            // The airlock's door, in the left wall.
            Block::new([-w - t, 0.0, -21.3], [-w, 3.0, -18.7], AirlockDoor),
            Block::new([-w - t, 0.0, -l], [-w, h, -21.3], Wall),
            Block::new([-w - t, 0.0, -18.7], [-w, h, l], Wall),
            Block::new([-w - t, 3.0, -21.3], [-w, h, -18.7], Wall),
            Block::new([w, 0.0, -l], [w + t, h, l], Wall),
            Block::new([-w, 0.0, l], [w, h, l + t], Wall),
            Block::new([-w, -t, -l], [w, 0.0, l], Floor),
            Block::new([-w, h, -l], [w, h + t, l], Ceiling),
            // The catwalk across the suit's chest, and its landing at the top of the stairs.
            Block::new([STAIR_X[0], CATWALK_Y - 0.4, CATWALK_Z[0]], [9.0, CATWALK_Y, CATWALK_Z[1]], Catwalk),
            Block::new(
                [STAIR_X[1], CATWALK_Y, CATWALK_Z[0] - 0.15],
                [9.0, CATWALK_Y + 1.1, CATWALK_Z[0]],
                Rail,
            ),
            Block::new([9.0, CATWALK_Y, CATWALK_Z[0]], [9.15, CATWALK_Y + 1.1, CATWALK_Z[1]], Rail),
            // The rail on the suit's side, open at the hatch.
            Block::new(
                [STAIR_X[1], CATWALK_Y, CATWALK_Z[1]],
                [-1.3, CATWALK_Y + 1.1, CATWALK_Z[1] + 0.15],
                Rail,
            ),
            Block::new([1.3, CATWALK_Y, CATWALK_Z[1]], [9.0, CATWALK_Y + 1.1, CATWALK_Z[1] + 0.15], Rail),
            Block::new([-13.2, 0.0, 1.7], [-12.8, CATWALK_Y - 0.4, 2.1], Pillar),
            Block::new([8.4, 0.0, 1.7], [8.8, CATWALK_Y - 0.4, 2.1], Pillar),
            // The gantry the suit stands in: a pillar at each corner, up to the crane's rail, wide
            // enough apart for any suit's wings and the gun it carries at its side.
            Block::new([-7.4, 0.0, 4.2], [-6.8, GANTRY_TOP, 4.8], Pillar),
            Block::new([6.8, 0.0, 4.2], [7.4, GANTRY_TOP, 4.8], Pillar),
            Block::new([-7.4, 0.0, 8.8], [-6.8, GANTRY_TOP, 9.4], Pillar),
            Block::new([6.8, 0.0, 8.8], [7.4, GANTRY_TOP, 9.4], Pillar),
            // The suit: its legs and its body, so nobody walks through it.
            Block::new([-2.7, 0.0, 4.3], [-0.2, 9.2, 7.6], Suit),
            Block::new([0.2, 0.0, 4.3], [2.7, 9.2, 7.6], Suit),
            Block::new([-2.6, 9.2, 3.5], [2.6, 17.5, 8.6], Suit),
            // The fabricator along the right wall, the stores' racks, and their consoles.
            Block::new([13.4, 0.0, 2.0], [w, 6.5, 14.0], Machine),
            Block::new([15.6, 0.0, -18.0], [w, 4.2, -6.0], Rack),
            Block::new([12.6, 0.0, 7.6], [13.4, 1.1, 8.4], Console),
            Block::new([15.0, 0.0, -12.4], [15.6, 1.1, -11.6], Console),
            Block::new([-14.9, 0.0, -24.0], [-14.1, 1.1, -23.2], Console),
            Block::new([6.1, 0.0, -1.6], [6.9, 1.1, -0.8], Console),
            // Crates at the back.
            Block::new([9.0, 0.0, 17.0], [11.0, 2.0, 19.0], Crate),
            Block::new([11.4, 0.0, 17.2], [13.2, 1.8, 19.0], Crate),
            Block::new([9.6, 2.0, 17.4], [11.0, 3.4, 18.8], Crate),
            Block::new([-6.0, 0.0, 19.0], [-3.6, 2.4, 21.4], Crate),
        ];
        // The stairs, each step solid to the floor.
        for k in 0..STEPS {
            let z = STAIR_Z0 + k as f32 * STEP_RUN;
            b.push(Block::new(
                [STAIR_X[0], 0.0, z],
                [STAIR_X[1], (k + 1) as f32 * STEP_RISE, z + STEP_RUN],
                Stair,
            ));
        }
        Self { blocks: b }
    }

    /// Whether a box overlaps anything solid.
    pub fn hits(&self, min: Vec3, max: Vec3) -> bool {
        self.blocks.iter().any(|b| overlap(min, max, b))
    }

    /// The pilot's feet at `feet` are standing where they could use `spot`, and looking at it
    /// (`dir`) near enough.
    pub fn can_use(spot: Spot, eye: Vec3, dir: Vec3) -> bool {
        let at = spot.at();
        let to = at - eye;
        let reach = if spot == Spot::Cockpit { 2.6 } else { 2.8 };
        to.length() < reach + 0.8 && dir.normalize_or_zero().dot(to.normalize_or_zero()) > 0.6
    }

    /// The place the pilot at `eye` looking along `dir` could use, if any (the nearest).
    pub fn spot_in_view(eye: Vec3, dir: Vec3) -> Option<Spot> {
        Spot::ALL
            .into_iter()
            .filter(|s| Self::can_use(*s, eye, dir))
            .min_by(|a, b| (a.at() - eye).length_squared().total_cmp(&(b.at() - eye).length_squared()))
    }

    /// Waypoints from `from` (feet) to where one stands to use `spot`: round the suit on the
    /// floor, and by the stairs to and from the catwalk.
    pub fn route(&self, from: Vec3, spot: Spot) -> Vec<Vec3> {
        let foot = Vec3::new(-15.0, 0.0, STAIR_Z0 - 1.2);
        let top = Vec3::new(-15.0, CATWALK_Y, 1.9);
        let on_catwalk = from.y > CATWALK_Y - 1.0;
        let (goal, _) = spot.stand();
        let mut out = Vec::new();
        let floor_leg = |out: &mut Vec<Vec3>, a: Vec3, b: Vec3| {
            // Round the suit's feet and the stairs, via a point clear of both.
            if self.floor_path_blocked(a, b) {
                let side = if (a.x + b.x) * 0.5 > -6.0 { 6.5 } else { -9.0 };
                out.push(Vec3::new(side, 0.0, -4.0));
            }
            out.push(b);
        };
        match (on_catwalk, goal.y > 1.0) {
            (false, false) => floor_leg(&mut out, from, goal),
            (false, true) => {
                floor_leg(&mut out, from, foot);
                out.push(top);
                out.push(goal);
            }
            (true, false) => {
                out.push(top);
                out.push(foot);
                floor_leg(&mut out, foot, goal);
            }
            (true, true) => out.push(goal),
        }
        out
    }

    /// Whether walking straight from `a` to `b` on the floor would run into something tall.
    fn floor_path_blocked(&self, a: Vec3, b: Vec3) -> bool {
        let steps = ((b - a).length() / 0.25).ceil().max(1.0) as usize;
        (0..=steps).any(|k| {
            let p = a + (b - a) * (k as f32 / steps as f32);
            let half = Vec3::new(0.45, 0.0, 0.45);
            self.blocks.iter().any(|blk| {
                blk.max.y > 0.35 && overlap(p - half + Vec3::Y * 0.4, p + half + Vec3::Y * 1.8, blk)
            })
        })
    }
}

fn overlap(min: Vec3, max: Vec3, b: &Block) -> bool {
    min.x < b.max.x
        && max.x > b.min.x
        && min.y < b.max.y
        && max.y > b.min.y
        && min.z < b.max.z
        && max.z > b.min.z
}

/// The suit's console's view of the suit in its gantry (`docs/UI.md`, "The suit's console"): while
/// its tab is open the camera leaves the pilot's eyes and stands off the suit's front, swung round
/// it as the page's drag says and as near as its wheel says, kept inside the bay's walls. It eases
/// in and out in a quarter of a second (`docs/UI.md`, rule 7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refit {
    /// The console's tab is open.
    pub on: bool,
    /// Round the suit, radians: 0 square on to its front, positive to its left (the viewer's right).
    pub yaw: f32,
    /// 1 the whole suit; more is nearer.
    pub zoom: f32,
    /// How far into the view, 0..1 (eased).
    pub blend: f32,
}

impl Default for Refit {
    fn default() -> Self {
        Self { on: false, yaw: Refit::YAW, zoom: 1.0, blend: 0.0 }
    }
}

impl Refit {
    /// Where it starts: a three-quarter view.
    pub const YAW: f32 = 0.3;
    /// How far round it swings either way (further, the gantry's pillars stand in the way).
    pub const YAW_MAX: f32 = 0.75;
    pub const ZOOM: (f32, f32) = (0.8, 2.4);
    /// The whole suit from this far off, at [`Refit::FOV_DEG`] (the bay doors are 30 m in front
    /// of it).
    pub const DISTANCE: f32 = 28.0;
    /// The view's vertical field, degrees: the suit fits the panel's clear middle, under its top
    /// and above its keys.
    pub const FOV_DEG: f32 = 66.0;
    /// Seconds to ease in or out.
    pub const EASE_S: f32 = 0.25;
    /// What the camera looks at: above the middle of a suit standing in the gantry, so the suit
    /// stands a little low in the view, where the panel's middle is clear.
    const AT: Vec3 = Vec3::new(SUIT_AT.x, 12.0, SUIT_AT.z);
    /// The eye, a little under it (a suit looks its size from below).
    const EYE_Y: f32 = 9.5;
    /// The camera keeps this far inside the walls, the doors and the ceiling.
    const MARGIN: f32 = 1.5;

    /// The page's word: the tab open or not, and the drag and the wheel.
    pub fn set(&mut self, on: bool, yaw: f32, zoom: f32) {
        self.on = on;
        if yaw.is_finite() {
            self.yaw = yaw.clamp(-Self::YAW_MAX, Self::YAW_MAX);
        }
        if zoom.is_finite() && zoom > 0.0 {
            self.zoom = zoom.clamp(Self::ZOOM.0, Self::ZOOM.1);
        }
    }

    /// `dt` seconds on: the blend towards in or out.
    pub fn step(&mut self, dt: f32) {
        let to = if self.on { 1.0 } else { 0.0 };
        let step = dt.max(0.0) / Self::EASE_S;
        self.blend = if self.blend < to { (self.blend + step).min(to) } else { (self.blend - step).max(to) };
    }

    /// The eye and what it looks at, in the bay (its walls hold the eye in).
    pub fn view(&self) -> (Vec3, Vec3) {
        let d = Self::DISTANCE / self.zoom;
        // The suit faces the doors (−z): its front is towards −z, its left towards +x.
        let eye = Vec3::new(Self::AT.x + d * self.yaw.sin(), Self::EYE_Y, Self::AT.z - d * self.yaw.cos());
        let m = Self::MARGIN;
        let eye = Vec3::new(
            eye.x.clamp(-HALF_WIDTH + m, HALF_WIDTH - m),
            eye.y.clamp(m, HEIGHT - m),
            eye.z.clamp(-HALF_LENGTH + m, HALF_LENGTH - m),
        );
        (eye, Self::AT)
    }

    /// The pilot's own eye and look-at (`walk`) blended towards the console's view, eased; and
    /// the field, from the pilot's (`fov_deg`).
    pub fn blended(&self, walk: (Vec3, Vec3), fov_deg: f32) -> (Vec3, Vec3, f32) {
        if self.blend <= 0.0 {
            return (walk.0, walk.1, fov_deg);
        }
        let t = self.blend * self.blend * (3.0 - 2.0 * self.blend);
        let (eye, at) = self.view();
        (walk.0.lerp(eye, t), walk.1.lerp(at, t), fov_deg + (Self::FOV_DEG - fov_deg) * t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_stand_clear_and_face_what_they_use() {
        let bay = Layout::new();
        for s in Spot::ALL {
            let (feet, facing) = s.stand();
            let body = Vec3::new(0.3, 0.0, 0.3);
            assert!(
                !bay.hits(feet - body + Vec3::Y * 0.05, feet + body + Vec3::Y * 1.8),
                "{s:?} stands in something"
            );
            let eye = feet + Vec3::Y * 1.62;
            assert!(Layout::can_use(s, eye, (s.at() - eye).normalize()), "{s:?} out of reach");
            assert_eq!(Layout::spot_in_view(eye, (s.at() - eye).normalize()), Some(s), "{s:?}");
            assert!(facing.dot((s.at() - feet).with_y(0.0).normalize()) > 0.7, "{s:?} faces away");
            assert_eq!(Spot::from_slug(s.slug()), Some(s));
        }
        // Looking away uses nothing.
        let (feet, facing) = Spot::Fabricator.stand();
        assert_eq!(Layout::spot_in_view(feet + Vec3::Y * 1.62, -facing), None);
    }

    #[test]
    fn a_mark_leads_to_every_place_and_to_the_cockpit_by_the_stairs() {
        // From where a pilot comes in, the cockpit's way is the stairs' foot; on them, the hatch.
        let (foot, words) = mark(Spot::Cockpit, SPAWN);
        assert!(foot.distance(SPAWN) < 7.0 && words.contains("STAIRS"), "{foot} {words}");
        let (hatch, words) = mark(Spot::Cockpit, Vec3::new(-15.0, STEP_RISE, STAIR_Z0 + 0.2));
        assert!((hatch - HATCH).with_y(0.0).length() < 0.01 && words == "COCKPIT");
        for spot in Spot::ALL.into_iter().filter(|s| *s != Spot::Cockpit) {
            let (at, words) = mark(spot, SPAWN);
            assert!((at - spot.at()).with_y(0.0).length() < 0.01 && words == spot.name());
            // Over the head of whoever stands at it, not up out of their view.
            let (feet, _) = spot.stand();
            assert!(at.y > 1.9 && at.y < 4.5 && at.distance(feet) < 5.0, "{spot:?}: {at}");
        }
    }

    #[test]
    fn the_boards_hang_clear_and_can_be_stencilled() {
        let bay = Layout::new();
        let all = boards();
        assert_eq!(all.len(), 6);
        for b in &all {
            assert!(crate::station::stencils(&b.sign.text), "{:?}", b.sign.text);
            // Over a pilot's head, and nothing before its face for a few metres.
            assert!(b.at.y - 0.5 * b.size.y > 2.0, "{:?}", b.sign.text);
            for k in 0..12 {
                let p = b.sign.at + b.sign.normal * (0.05 + 0.25 * k as f32);
                assert!(!bay.hits(p - Vec3::splat(0.01), p + Vec3::splat(0.01)), "{:?}", b.sign.text);
            }
        }
    }

    #[test]
    fn the_stairs_climb_to_the_catwalk() {
        let bay = Layout::new();
        let top = bay.blocks.iter().filter(|b| b.look == Look::Stair).map(|b| b.max.y).fold(0.0, f32::max);
        assert!((top - CATWALK_Y).abs() < 1e-4, "{top}");
        // The hatch is at a pilot's eye on the catwalk.
        assert!((HATCH.y - (CATWALK_Y + 1.62)).abs() < 1.0);
        const { assert!(HATCH.z > CATWALK_Z[1]) };
    }
    #[test]
    fn the_consoles_view_frames_the_suit_from_inside_the_bay() {
        let inside = |p: Vec3| p.x.abs() < HALF_WIDTH && p.z.abs() < HALF_LENGTH && p.y > 0.0 && p.y < HEIGHT;
        let mut r = Refit::default();
        for yaw in [-3.0, -0.75, -0.4, 0.0, 0.3, 0.6, 0.75, 3.0] {
            for zoom in [0.1, 0.8, 1.0, 2.4, 9.0] {
                r.set(true, yaw, zoom);
                let (eye, at) = r.view();
                assert!(inside(eye), "{yaw} {zoom}: {eye}");
                // In front of the suit (it faces the doors) and looking at it.
                assert!(eye.z < SUIT_AT.z - 2.0, "{yaw} {zoom}: {eye}");
                assert!((at - eye).length() > 8.0);
            }
        }
        // Square on and zoomed out, the whole suit (19 m) fits the panel's clear middle, about
        // three fifths of the view.
        r.set(true, 0.0, 1.0);
        let (eye, at) = r.view();
        let seen = 2.0 * (at - eye).length() * (Refit::FOV_DEG.to_radians() / 2.0).tan();
        assert!(seen * 0.6 > 20.0, "{seen}");
        // Swung round as far as it goes, the gantry's front pillars (x ±7, z 4.2) stay behind the
        // line to the suit's middle.
        r.set(true, Refit::YAW_MAX, 1.0);
        let (eye, at) = r.view();
        let k = (eye.x - 7.0) / (eye.x - at.x);
        assert!(eye.z + k * (at.z - eye.z) < 4.2, "{eye}");
        // Nonsense from the page is ignored.
        r.set(true, f32::NAN, f32::INFINITY);
        assert_eq!((r.yaw, r.zoom), (Refit::YAW_MAX, 1.0));
    }

    #[test]
    fn the_consoles_view_eases_in_and_out_in_a_quarter_second() {
        let mut r = Refit::default();
        let walk = (Vec3::new(6.5, 1.6, -3.0), Vec3::new(6.5, 1.3, -1.2));
        assert_eq!(r.blended(walk, 70.0), (walk.0, walk.1, 70.0));
        r.set(true, Refit::YAW, 1.0);
        for _ in 0..15 {
            r.step(1.0 / 60.0);
        }
        assert_eq!(r.blend, 1.0);
        let (eye, at, fov) = r.blended(walk, 70.0);
        assert_eq!((eye, at), r.view());
        assert!((fov - Refit::FOV_DEG).abs() < 1e-4);
        r.set(false, 0.0, 0.0);
        r.step(0.1);
        assert!(r.blend > 0.0 && r.blend < 1.0);
        r.step(0.2);
        assert_eq!(r.blended(walk, 70.0), (walk.0, walk.1, 70.0));
    }
}
