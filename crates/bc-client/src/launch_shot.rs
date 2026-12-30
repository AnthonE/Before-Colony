//! The launch shot: after the bay's catapult cuts to black, the camera opens outside, where the suit
//! is thrown out of its pilot's own bay door on the spinning bay ring (`bc_sim::colony::hub`), and
//! watches it go before handing over to the chase camera. It rides with the suit a little ahead and
//! to the side, outside the ring, its up toward the colony's axis (the bay's), so the open door and
//! the ring wheel away behind.
//!
//! The shot holds for [`HOLD_SECS`], then blends into the chase camera over [`BLEND_SECS`]; any
//! flight key cuts it short. Only the drawing: the suit flies as the server flies it throughout.

use bc_sim::bodies::Body;
use bc_sim::colony::hub::bay_pose;
use bevy::prelude::*;

use crate::camera::MainCamera;
use crate::net::GameClient;
use crate::onfoot::{OnFoot, Seq};
use crate::page::Ui;
use crate::view::{CameraTarget, DrawnBodies};

/// How long the shot holds outside, s, and how long it blends into the chase camera after, s.
pub const HOLD_SECS: f32 = 2.6;
pub const BLEND_SECS: f32 = 1.2;

/// The shot going on, if any.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct LaunchShot {
    /// When it began (the page's clock, s).
    since: Option<f64>,
    /// The bay the suit came out of.
    pub bay: u8,
    /// The camera's place round the suit and its up, fixed as the shot begins (sector frame).
    ahead: Vec3,
    side: Vec3,
    up: Vec3,
    /// A flight key cut the hold short at this moment (the blend starts then).
    cut: Option<f64>,
    /// How many shots have begun (for the E2E tests: one may be over between their looks).
    pub count: u32,
    /// How far off its place by its door the suit's been drawn, at the most, m (for them too).
    off: Option<f32>,
}

impl LaunchShot {
    /// Seconds into the shot at `now`, while it's on.
    fn t(&self, now: f64) -> Option<f32> {
        let t = (now - self.since?) as f32;
        (t < HOLD_SECS + BLEND_SECS).then_some(t)
    }

    /// The shot is on (holding, or blending into the chase camera).
    pub fn active(&self, now: f64) -> bool {
        self.t(now).is_some()
    }

    /// The shot has the view: it's not yet halfway to handing over to the pilot's.
    pub fn holds(&self, now: f64) -> bool {
        self.active(now) && self.handover(now) < 0.5
    }

    /// How far the shot has handed over to the chase camera at `now`, 0..1.
    fn handover(&self, now: f64) -> f32 {
        let Some(since) = self.since else { return 1.0 };
        let from = self.cut.map_or(since + f64::from(HOLD_SECS), |c| c.min(since + f64::from(HOLD_SECS)));
        smoothstep(0.0, BLEND_SECS, (now - from) as f32)
    }
}

fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Says whether the pilot's launch is going on, from the climb into the cockpit to the end of the shot:
/// the hub, whose door the suit's thrown out of, is drawn on the suit's own clock for it
/// (`bc_client_core::clock::HubClock`).
pub fn watch_launch(me: Res<OnFoot>, shot: Res<LaunchShot>, game: NonSend<GameClient>) {
    let on =
        matches!(me.seq, Seq::Boarding | Seq::Venting | Seq::Catapult) || shot.active(crate::net::now_s());
    let mut g = game.borrow_mut();
    if g.core.launch_watched != on {
        g.core.launch_watched = on;
    }
}

/// Starts the shot as a launch's catapult ends (or is skipped) and the pilot is out: the sequence
/// on foot went from venting or the catapult straight to flying.
pub fn begin_launch_shot(
    me: Res<OnFoot>,
    game: NonSend<GameClient>,
    bodies: Res<DrawnBodies>,
    mut ui: ResMut<Ui>,
    mut shot: ResMut<LaunchShot>,
    mut was: Local<Seq>,
) {
    let seq = me.seq;
    let launched = matches!(*was, Seq::Venting | Seq::Catapult) && seq == Seq::Walking;
    *was = seq;
    if !launched {
        return;
    }
    let g = game.borrow();
    if g.core.hangar.place != Some(bc_econ::wire::Place::Space) {
        return;
    }
    let now = crate::net::now_s();
    let bay = g.core.hangar.bay;
    // Out of the door, its up toward the axis, the side the way the spin carries the bay.
    let tick = bodies.hub.max(0.0);
    let p = bay_pose(bay, tick.floor() as u32, tick.fract() as f32);
    let (ahead, side, up) = (p.rot * -Vec3::X, p.rot * Vec3::Z, p.rot * -Vec3::Y);
    *shot = LaunchShot { since: Some(now), bay, ahead, side, up, count: shot.count + 1, ..default() };
    ui.news(
        format!("BAY {bay:02} · OUT OF ITS DOOR · HOME: AT REST IN THE DOCK'S RING OFF THE HUB'S MOUTH"),
        false,
    );
}

/// While the shot is on, the camera: placed round the suit as drawn, looking back at it (the door
/// behind it), then easing into the chase camera `follow` placed this frame.
pub fn launch_camera(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    target: Res<CameraTarget>,
    mut shot: ResMut<LaunchShot>,
    mut cam: Query<&mut Transform, With<MainCamera>>,
) {
    let now = crate::net::now_s();
    let Some(t) = shot.t(now) else { return };
    let Some(suit) = target.0 else { return };
    let Ok(mut tf) = cam.single_mut() else { return };
    // Flying by hand cuts the hold short.
    let flown =
        [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD, KeyCode::Space, KeyCode::ShiftLeft]
            .into_iter()
            .any(|k| keys.just_pressed(k))
            || mouse.just_pressed(MouseButton::Left);
    if flown && shot.cut.is_none() && t < HOLD_SECS {
        shot.cut = Some(now);
    }
    // Ahead of the suit and to the side, swinging round behind it as the hold goes on.
    let u = smoothstep(0.0, HOLD_SECS, t);
    let (ahead, side, up) = (shot.ahead, shot.side, shot.up);
    let near = ahead * 55.0 + side * 40.0 + up * 18.0;
    let far = ahead * 15.0 + side * 55.0 + up * 22.0;
    let eye = suit.pos + near.lerp(far, u);
    let held = Transform::from_translation(eye).looking_at(suit.pos, up);
    let k = shot.handover(now);
    let chase = *tf;
    tf.translation = held.translation.lerp(chase.translation, k);
    tf.rotation = held.rotation.slerp(chase.rotation, k);
}

/// Opens the pilot's bay door while their suit rides its cradle in it and as it's thrown out (the
/// door isn't drawn), and closes it again once the suit is clear.
pub fn open_bay_doors(
    game: NonSend<GameClient>,
    shot: Res<LaunchShot>,
    mut doors: Query<(&crate::colony::BayDoor, &mut Visibility)>,
) {
    let g = game.borrow();
    let now = crate::net::now_s();
    let open = g.core.predict.bay().or(shot.active(now).then_some(shot.bay));
    for (door, mut vis) in &mut doors {
        let want = if Some(door.0) == open { Visibility::Hidden } else { Visibility::Inherited };
        vis.set_if_neq(want);
    }
}

/// For the E2E tests: whether the launch shot is on, and how far off its true place by its door the
/// suit's been drawn in it, m: the door moves 40 m/s, so drawn on another clock than the suit it's
/// somewhere else (−1 till there's been a shot).
pub fn publish_launch_shot(
    game: NonSend<GameClient>,
    target: Res<CameraTarget>,
    bodies: Res<DrawnBodies>,
    mut shot: ResMut<LaunchShot>,
    mut dev: ResMut<crate::dev_hooks::DevStatus>,
) {
    let on = shot.active(crate::net::now_s());
    let door = Body::Bay(shot.bay);
    let own = game.borrow().core.own_view().map(|v| v.t);
    if on
        && let (Some(suit), Some(t)) = (target.0, own)
        && let (Some(drawn), Some(then)) = (bodies.pose(door), bodies.set.pose_at(door, t))
    {
        let off = drawn.to_local(suit.pos).distance(then.to_local(suit.pos));
        shot.off = Some(shot.off.unwrap_or(0.0).max(off));
    }
    dev.set("launch_shot", on);
    dev.set("launch_holds", shot.holds(crate::net::now_s()));
    dev.set("launch_shots", shot.count);
    dev.set("launch_off", shot.off.map_or(-1.0, f64::from));
}
