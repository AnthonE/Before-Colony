//! What stands on a lift's square (`town::BlockUse::Square`): the stalls facing the lift, the trees in
//! their boxes, the hedges along the boulevard, the benches, and the court in the middle of it with a
//! basin, a lawn, or, at Hub Gate, the First Argo on its plinth. A closed form of the block, like the
//! rest of the town: [`each_thing`] is what's drawn, and every thing's box is one of the town's
//! (`town::each_block_box`), so it's what's walked round and driven into too.
//!
//! **A block's own measure** ([`Plan`]): `u` m in from its edge along the boulevard and `v` m from its
//! edge along the lift's avenue, so the four blocks of a square are one plan turned about its middle.
//! Its edges, where the crowd walks (`street::WALK_IN`), and the strip by the lift's door stay clear.

use crate::colony::town::{self, BOULEVARD_COLUMNS, BlockId, CELLS, CELLS_PER_DISTRICT, TownBox};

/// One of a square's things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    /// A clipped hedge in a long bed, flowers along it.
    Hedge,
    /// A tree in a box of its own.
    Tree,
    Bench,
    /// The square's `k`th stall, its counter on the side it faces.
    Stall(u8),
    /// The step round the First Argo's plinth, and the plinth.
    Step,
    Plinth,
    /// A basin of water, and the pillar in its middle.
    Basin,
    Pillar,
    /// A raised lawn with trees on it.
    Lawn,
}

/// A thing where it stands: its box in the town's coordinates round its own cell, and the way it faces
/// (`x` across the ring, `t` round it: one of them ±1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub thing: Thing,
    pub b: TownBox,
    pub face: (f32, f32),
}

/// What's in the middle of a block of a square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Court {
    /// The First Argo, on its plinth: Hub Gate's, on the block ahead of whoever wakes there.
    FirstArgo,
    Basin,
    Lawn,
}

/// The middle of a block's court, `(u, v)` m, and how far from it the court's paving reaches.
pub const COURT: (f32, f32) = (28.0, 42.0);
pub const COURT_R: f32 = 15.0;
/// The plinth: half its width and its height; and its step's.
pub const PLINTH: (f32, f32) = (4.6, 1.9);
pub const STEP: (f32, f32) = (6.0, 0.4);
/// A basin's, or a lawn's, half width and its rim's height; the pillar's.
pub const BED: (f32, f32) = (7.0, 0.5);
const PILLAR: (f32, f32) = (0.6, 3.2);
/// Half a tree's box's width, and the height of the boxes and beds: over a step up.
pub const TREE_BOX: f32 = 1.1;
pub const BED_H: f32 = 0.55;

/// The stalls' row: where the first one's middle is along `u`, how far apart they are, its `v` from
/// front to back, half a stall's width, and its height.
const STALLS: u8 = 3;
const STALL_U: (f32, f32) = (29.5, 14.75);
const STALL_V: (f32, f32) = (17.5, 20.3);
const STALL_HALF: f32 = 2.5;
pub const STALL_H: f32 = 3.0;

/// The trees' grid, `u` by `v`, m.
const TREES_U: [f32; 6] = [24.0, 38.0, 52.0, 66.0, 80.0, 94.0];
const TREES_V: [f32; 6] = [14.0, 28.0, 42.0, 56.0, 70.0, 84.0];
/// The hedges' beds along the boulevard: their `u`, and each one's `v`.
const HEDGE_U: (f32, f32) = (8.5, 11.0);
const HEDGES_V: [(f32, f32); 5] = [(12.0, 24.0), (28.0, 40.0), (44.0, 56.0), (60.0, 72.0), (76.0, 88.0)];
/// The benches round the court, each its middle and the way it faces (`u`, `v`): two that look at what's
/// in it, two on the boulevard's side with their backs to the hedges.
const BENCHES: [((f32, f32), (f32, f32)); 6] = [
    ((41.5, 42.0), (-1.0, 0.0)),
    ((28.0, 55.5), (0.0, -1.0)),
    ((12.0, 34.0), (1.0, 0.0)),
    ((12.0, 50.0), (1.0, 0.0)),
    ((59.0, 35.0), (0.0, -1.0)),
    ((73.0, 49.0), (0.0, -1.0)),
];
/// A bench's half length and half depth, and its seat's height.
const BENCH: (f32, f32) = (1.2, 0.27);
pub const SEAT: f32 = 0.44;

/// The block the First Argo stands on: Hub Gate's, on the side its fore traffic runs to.
pub const FIRST_ARGO: BlockId = BlockId::new(CELLS - 1, BOULEVARD_COLUMNS.0);

/// Most boxes a square's block stands as.
pub const MAX_THINGS: usize = 48;

/// A square's block in its own measure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    r: TownBox,
    /// Which way across and round the ring `u` and `v` grow.
    pub across: f32,
    pub round: f32,
}

impl Plan {
    /// Block `id`'s, if it's one of a lift's square's.
    pub fn of(id: BlockId) -> Option<Plan> {
        town::is_square(id).then(|| Plan {
            r: town::block_rect(id),
            across: if id.column == BOULEVARD_COLUMNS.0 { -1.0 } else { 1.0 },
            // The lift's at its cell's start, or its end.
            round: if id.cell.is_multiple_of(CELLS_PER_DISTRICT) { 1.0 } else { -1.0 },
        })
    }

    /// Where `(u, v)` is, `(x, t)`.
    pub fn at(&self, u: f32, v: f32) -> (f32, f32) {
        let x = if self.across < 0.0 { self.r.x1 - u } else { self.r.x0 + u };
        let t = if self.round < 0.0 { self.r.t1 - v } else { self.r.t0 + v };
        (x, t)
    }

    /// The box about `(u, v)`, `hu` and `hv` either side of it, from `h0` up to `h1`.
    fn about(&self, (u, v): (f32, f32), hu: f32, hv: f32, h0: f32, h1: f32) -> TownBox {
        let (x, t) = self.at(u, v);
        TownBox::new(x - hu, x + hu, t - hv, t + hv, h0, h1)
    }

    /// A way in `(u, v)`, in `(x, t)`.
    pub fn way(&self, (du, dv): (f32, f32)) -> (f32, f32) {
        (du * self.across, dv * self.round)
    }

    /// The heading (the walker's yaw: 0 faces −t, a quarter turn +x) looking the way `(du, dv)`.
    fn yaw(&self, way: (f32, f32)) -> f32 {
        let (x, t) = self.way(way);
        crate::math::atan2(x, -t)
    }
}

/// What's in the middle of square block `id`.
pub fn court(id: BlockId) -> Court {
    if id == FIRST_ARGO {
        Court::FirstArgo
    } else if town::mix(u32::from(id.cell), u32::from(id.column), 0xC0_27) & 1 == 0 {
        Court::Basin
    } else {
        Court::Lawn
    }
}

/// The spots in a square's block for its trees: `(u, v)`.
fn each_tree(f: &mut impl FnMut(f32, f32)) {
    for u in TREES_U {
        for v in TREES_V {
            // Clear of the court, and of the stalls' row and whoever's at their counters.
            let court = u < COURT.0 + COURT_R + 4.0 && v < COURT.1 + COURT_R + 4.0;
            if !court {
                f(u, v);
            }
        }
    }
}

/// Everything standing on square block `id` (nothing on any other), in the town's coordinates round its
/// own cell.
pub fn each_thing(id: BlockId, f: &mut impl FnMut(Stand)) {
    let Some(p) = Plan::of(id) else { return };
    let mut put = |thing, b, way: (f32, f32)| f(Stand { thing, b, face: p.way(way) });
    match court(id) {
        Court::FirstArgo => {
            put(Thing::Step, p.about(COURT, STEP.0, STEP.0, 0.0, STEP.1), (0.0, -1.0));
            put(Thing::Plinth, p.about(COURT, PLINTH.0, PLINTH.0, 0.0, PLINTH.1), (0.0, -1.0));
        }
        Court::Basin => {
            put(Thing::Basin, p.about(COURT, BED.0, BED.0, 0.0, BED.1), (0.0, -1.0));
            put(Thing::Pillar, p.about(COURT, PILLAR.0, PILLAR.0, 0.0, PILLAR.1), (0.0, -1.0));
        }
        Court::Lawn => put(Thing::Lawn, p.about(COURT, BED.0, BED.0, 0.0, BED.1), (0.0, -1.0)),
    }
    for k in 0..STALLS {
        let at = (STALL_U.0 + STALL_U.1 * f32::from(k), 0.5 * (STALL_V.0 + STALL_V.1));
        let b = p.about(at, STALL_HALF, 0.5 * (STALL_V.1 - STALL_V.0), 0.0, STALL_H);
        put(Thing::Stall(k), b, (0.0, -1.0));
    }
    for (v0, v1) in HEDGES_V {
        let at = (0.5 * (HEDGE_U.0 + HEDGE_U.1), 0.5 * (v0 + v1));
        let b = p.about(at, 0.5 * (HEDGE_U.1 - HEDGE_U.0), 0.5 * (v1 - v0), 0.0, BED_H);
        put(Thing::Hedge, b, (-1.0, 0.0));
    }
    for (at, way) in BENCHES {
        let (hu, hv) = if way.0 == 0.0 { (BENCH.0, BENCH.1) } else { (BENCH.1, BENCH.0) };
        put(Thing::Bench, p.about(at, hu, hv, 0.0, SEAT), way);
    }
    each_tree(&mut |u, v| {
        put(Thing::Tree, p.about((u, v), TREE_BOX, TREE_BOX, 0.0, BED_H), (0.0, -1.0));
    });
}

/// How somebody about a square holds themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    Standing,
    Sitting,
}

/// Where the `j`th of a square block's people about it is, `(x, t)`, their heading, and how they hold
/// themselves: at the first stall's counter and beside it, behind the counter, looking up at what's in the
/// court, and on two of the benches.
pub fn about(id: BlockId, j: u32) -> Option<(f32, f32, f32, About)> {
    let p = Plan::of(id)?;
    let counter = STALL_V.0 - 0.55;
    let bench = |k: usize, off: f32| {
        let ((u, v), way) = BENCHES[k];
        // (Along the seat, and on it.)
        let along = (way.1.abs() * off, way.0.abs() * off);
        ((u + along.0 + way.0 * 0.05, v + along.1 + way.1 * 0.05), way, About::Sitting)
    };
    let ((u, v), way, how) = match j {
        0 => ((STALL_U.0 - 0.7, counter), (0.0, 1.0), About::Standing),
        1 => ((STALL_U.0, STALL_V.0 + 1.5), (0.0, -1.0), About::Standing),
        2 => ((COURT.0 - 3.5, COURT.1 - COURT_R + 4.0), (0.25, 1.0), About::Standing),
        3 => bench(0, -0.5),
        4 => bench(2, 0.55),
        5 => ((STALL_U.0 + STALL_U.1 + 0.6, counter), (-0.2, 1.0), About::Standing),
        _ => return None,
    };
    let (x, t) = p.at(u, v);
    Some((x, t, p.yaw(way), how))
}

#[cfg(test)]
#[allow(clippy::disallowed_types, clippy::disallowed_methods, clippy::disallowed_macros)]
mod tests {
    use super::*;
    use crate::colony::street::WALK_IN;
    use alloc::vec::Vec;

    fn squares() -> impl Iterator<Item = BlockId> {
        (0..CELLS)
            .flat_map(|cell| [BOULEVARD_COLUMNS.0, BOULEVARD_COLUMNS.1].map(|c| BlockId::new(cell, c)))
            .filter(|id| town::is_square(*id))
    }

    fn things(id: BlockId) -> Vec<Stand> {
        let mut out = Vec::new();
        each_thing(id, &mut |s| out.push(s));
        out
    }

    #[test]
    fn a_squares_things_keep_apart_and_off_its_edges() {
        let mut n = 0;
        for id in squares() {
            let all = things(id);
            assert!(all.len() <= MAX_THINGS, "{} things", all.len());
            // Room for the crowd's two files round it, and a few metres by the boulevard's side for
            // whoever comes from the lift.
            let clear = town::block_rect(id).inset(WALK_IN + 3.0);
            for (k, a) in all.iter().enumerate() {
                let b = a.b;
                assert!(
                    b.x0 > clear.x0 && b.x1 < clear.x1 && b.t0 > clear.t0 && b.t1 < clear.t1,
                    "{id:?} {a:?}"
                );
                for o in &all[k + 1..] {
                    // (The plinth stands on its step, the pillar in its basin.)
                    let one = matches!(a.thing, Thing::Step | Thing::Basin)
                        && matches!(o.thing, Thing::Plinth | Thing::Pillar);
                    assert!(one || !b.overlaps(&o.b), "{id:?}: {a:?} in {o:?}");
                }
            }
            n += 1;
        }
        assert_eq!(n, 4 * usize::from(town::LIFTS));
        assert_eq!(squares().filter(|id| court(*id) == Court::FirstArgo).count(), 1);
    }

    #[test]
    fn whoevers_about_a_square_has_their_place() {
        for id in squares() {
            let all = things(id);
            for j in 0..6 {
                let (x, t, _, how) = about(id, j).unwrap();
                let on = all.iter().find(|s| (s.b.x0..s.b.x1).contains(&x) && (s.b.t0..s.b.t1).contains(&t));
                match on.map(|s| s.thing) {
                    Some(Thing::Bench) => assert_eq!(how, About::Sitting, "{id:?} {j}"),
                    // (Whose stall it is.)
                    Some(Thing::Stall(0)) => assert_eq!((j, how), (1, About::Standing), "{id:?}"),
                    Some(other) => panic!("{id:?}: {j} is in {other:?}"),
                    None => {
                        assert_eq!(how, About::Standing, "{id:?}: {j} sits on nothing");
                        assert!(town::stands_clear(x, t), "{id:?}: {j} at {x} {t}");
                    }
                }
            }
            assert_eq!(about(id, 6), None);
        }
        assert_eq!(about(BlockId::new(4, 6), 0), None, "not a square's");
    }
}
