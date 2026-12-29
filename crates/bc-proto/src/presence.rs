//! The colony's people on foot ("the plaza"): where each pilot walking it is, off the sector's
//! tick. Pilots on foot send their own pose ([`PosePacket`], about 15 a second); the session task
//! relays the people near each of them ([`PlazaWriter`] / [`PlazaReader`], 10 a second, and twice a
//! second in the bay as a heartbeat that carries the sector's tick).
//!
//! A pose is on a floor, in its own coordinates (`bc_sim::colony::deck::DeckPos`: `x` along the axis,
//! `s` round the deck, `h` up), at about 8 mm steps: the base's deck in the hub ([`BASE_DECK`],
//! `docs/RING.md`), or the ring's floor, the town ([`RING_DECK`], `docs/FREE_ROAM.md`), which is
//! 18.85 km round and 2 km across, so on the wire its `s` goes in the long field and its `x` in the
//! short one ([`PoseCodes`]). Nothing here allocates.
//!
//! How much the Watch wants each person ([`PersonPose::heat`], 0 to 5) rides in the plaza's
//! datagrams beside their pose, written there by the server from the heat it holds
//! (`docs/OPEN_CITY.md`, "Heat and the Watch"): a pose a client sends carries none.

use crate::{BitReader, BitWriter, DecodeError, MAX_DATAGRAM, PACKET_KIND_BITS, PacketKind};

/// The base's deck in the hub's drum (`bc_sim::colony::deck::BASE`): Bay Row and the Muster's
/// buildings.
pub const BASE_DECK: u8 = 0;
/// The ring's floor, where the town is (`bc_sim::colony::deck::RING`).
pub const RING_DECK: u8 = 1;
/// The floors a pose can be on.
pub const FLOORS: u8 = 2;
pub(crate) const FLOOR_BITS: u32 = 1;
const _: () = assert!(FLOORS as u32 <= 1 << FLOOR_BITS);
/// On the ring's floor a pose's `s` (round the ring, 0 to 18,850 m) travels in `x`'s field, less
/// this, and its `x` (across it, ±1,000 m) in `s`'s, plus [`RING_X`]: both at the same 8 mm steps.
const RING_S: f32 = 8_192.0;
const RING_X: f32 = 2_048.0;
/// `x` along: [−`X_HALF`, `X_HALF`) m.
const X_HALF: f32 = 16_384.0;
pub(crate) const X_BITS: u32 = 22;
/// `s` across: [0, `S_SPAN`) m.
const S_SPAN: f32 = 4_096.0;
pub(crate) const S_BITS: u32 = 19;
/// `h` up: [`H_MIN`, `H_MIN` + `H_SPAN`) m (a canal's bed to the tallest roof).
const H_MIN: f32 = -8.0;
const H_SPAN: f32 = 256.0;
pub(crate) const H_BITS: u32 = 15;
pub(crate) const YAW_BITS: u32 = 10;
pub(crate) const PITCH_BITS: u32 = 8;
/// Speed over the ground: [0, `SPEED_MAX`] m/s.
pub(crate) const SPEED_MAX: f32 = 12.6;
pub(crate) const SPEED_BITS: u32 = 6;
/// What a pilot rides ([`PersonPose::ride`]).
pub(crate) const RIDE_BITS: u32 = 2;
/// A pose's body on the wire, bits (its floor apart): its fields, and whether it's grounded, running
/// and striking.
pub const POSE_BITS: u32 = X_BITS + S_BITS + H_BITS + YAW_BITS + PITCH_BITS + SPEED_BITS + 3 + RIDE_BITS;
/// A person's heat in a plaza datagram ([`PersonPose::heat`]), and the most it is.
pub const HEAT_BITS: u32 = 3;
pub const MAX_HEAT: u8 = 5;
const _: () = assert!((MAX_HEAT as u32) < (1 << HEAT_BITS));
/// [`PersonPose::ride`] for a pilot driving a car.
pub const RIDE_CAR: u8 = 1;
/// [`PersonPose::ride`] for a pilot knocked down on foot (`bc_sim::colony::brawl`), lying where they
/// fell: the server's, written into the poses it relays from the state it holds (a client's pose
/// that says it is refused).
pub const RIDE_DOWN: u8 = 2;
/// How long before the plaza's tick the server heard a person's pose, in 10 ms steps.
const AGE_BITS: u32 = 6;
/// Bits of a person's id: their session's (`ControlMsg::Welcome::client_slot`), never 0 or 65,535.
pub const PERSON_ID_BITS: u32 = 16;
/// What one person takes in a plaza datagram, bits.
pub const PERSON_BITS: u32 = PERSON_ID_BITS + AGE_BITS + POSE_BITS + HEAT_BITS;
/// The most people a plaza datagram carries.
pub const MAX_PEOPLE: usize = 48;
const PLAZA_HEADER_BITS: u32 = PACKET_KIND_BITS + 32 + 1 + FLOOR_BITS;

/// One pilot on foot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PersonPose {
    /// The floor they're on: [`BASE_DECK`] or [`RING_DECK`].
    pub floor: u8,
    /// Along the colony's axis, m.
    pub x: f32,
    /// Round the floor from its seam, m.
    pub s: f32,
    /// Feet above the ground, m.
    pub h: f32,
    /// Heading, rad: the walker's yaw (0 faces −s, across the floor; τ/4 faces +x, along it).
    pub yaw: f32,
    /// Looking up (+) or down, rad.
    pub pitch: f32,
    /// Over the ground, m/s.
    pub speed: f32,
    pub grounded: bool,
    pub running: bool,
    /// What they ride: 0 nothing (on foot); [`RIDE_CAR`] driving one (where it is, its heading, its
    /// speed); [`RIDE_DOWN`] knocked down, lying there (the server's only).
    pub ride: u8,
    /// On foot, a blow being thrown, while its swing plays (how everyone else draws it; what it hits
    /// is the server's, `Request::Strike`).
    pub strike: bool,
    /// How much the Watch wants them, 0 to [`MAX_HEAT`]: the server's, in the plaza's datagrams
    /// only (never sent in a [`PosePacket`]).
    pub heat: u8,
}

impl PersonPose {
    /// Driving a car.
    pub fn driving(&self) -> bool {
        self.ride == RIDE_CAR
    }

    /// Knocked down, lying where they fell ([`RIDE_DOWN`]).
    pub fn down(&self) -> bool {
        self.ride == RIDE_DOWN
    }

    /// On foot and throwing a blow ([`PersonPose::strike`]).
    pub fn striking(&self) -> bool {
        self.ride == 0 && self.strike
    }
}

fn unit(v: f32, lo: f32, span: f32, bits: u32) -> u32 {
    let max = (1u32 << bits) - 1;
    let q = ((v - lo) / span * (1u32 << bits) as f32 + 0.5) as i64;
    q.clamp(0, i64::from(max)) as u32
}

fn ununit(q: u32, lo: f32, span: f32, bits: u32) -> f32 {
    lo + q as f32 * span / (1u32 << bits) as f32
}

const TAU: f32 = core::f32::consts::TAU;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;

/// An angle in [0, τ).
fn wrap(a: f32) -> f32 {
    let r = a % TAU;
    if r < 0.0 { r + TAU } else { r }
}

impl PersonPose {
    /// How far a pose may move on the wire (half a step), per field: x, s, h (m) and yaw (rad).
    pub const STEP: [f32; 4] = [
        2.0 * X_HALF / (1u32 << X_BITS) as f32,
        S_SPAN / (1u32 << S_BITS) as f32,
        H_SPAN / (1u32 << H_BITS) as f32,
        TAU / (1u32 << YAW_BITS) as f32,
    ];

    pub(crate) fn write_body(&self, w: &mut BitWriter<'_>) {
        PoseCodes::of(self).write(w);
    }

    pub(crate) fn read_body(r: &mut BitReader<'_>, floor: u8) -> Self {
        PoseCodes::read(r).pose(floor)
    }
}

/// A pose's body as the integer codes it travels as (its floor apart).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PoseCodes {
    pub x: u32,
    pub s: u32,
    pub h: u32,
    pub yaw: u32,
    pub pitch: u32,
    pub speed: u32,
    pub grounded: bool,
    pub running: bool,
    pub ride: u8,
    pub strike: bool,
}

impl PoseCodes {
    /// The codes `p` travels as.
    pub fn of(p: &PersonPose) -> Self {
        // On the ring's floor, the long way round goes in the long field.
        let (x, s) = if p.floor == RING_DECK { (p.s - RING_S, p.x + RING_X) } else { (p.x, p.s) };
        Self {
            x: unit(x, -X_HALF, 2.0 * X_HALF, X_BITS),
            s: unit(s, 0.0, S_SPAN, S_BITS),
            h: unit(p.h, H_MIN, H_SPAN, H_BITS),
            // Round the circle: a heading just short of τ goes as 0.
            yaw: ((wrap(p.yaw) / TAU * (1u32 << YAW_BITS) as f32 + 0.5) as u32) & ((1 << YAW_BITS) - 1),
            pitch: unit(p.pitch, -HALF_PI, 2.0 * HALF_PI, PITCH_BITS),
            speed: unit(p.speed, 0.0, SPEED_MAX, SPEED_BITS),
            grounded: p.grounded,
            running: p.running,
            ride: p.ride.min((1 << RIDE_BITS) - 1),
            strike: p.strike,
        }
    }

    /// What the codes say, on floor `floor`.
    pub fn pose(&self, floor: u8) -> PersonPose {
        let (x, s) = (ununit(self.x, -X_HALF, 2.0 * X_HALF, X_BITS), ununit(self.s, 0.0, S_SPAN, S_BITS));
        let (x, s) = if floor == RING_DECK { (s - RING_X, x + RING_S) } else { (x, s) };
        PersonPose {
            floor,
            x,
            s,
            h: ununit(self.h, H_MIN, H_SPAN, H_BITS),
            yaw: ununit(self.yaw, 0.0, TAU, YAW_BITS),
            pitch: ununit(self.pitch, -HALF_PI, 2.0 * HALF_PI, PITCH_BITS),
            speed: ununit(self.speed, 0.0, SPEED_MAX, SPEED_BITS),
            grounded: self.grounded,
            running: self.running,
            ride: self.ride,
            strike: self.strike,
            heat: 0,
        }
    }

    pub(crate) fn write(&self, w: &mut BitWriter<'_>) {
        w.write_bits(self.x, X_BITS);
        w.write_bits(self.s, S_BITS);
        w.write_bits(self.h, H_BITS);
        w.write_bits(self.yaw, YAW_BITS);
        w.write_bits(self.pitch, PITCH_BITS);
        w.write_bits(self.speed, SPEED_BITS);
        w.write_bool(self.grounded);
        w.write_bool(self.running);
        w.write_bits(u32::from(self.ride), RIDE_BITS);
        w.write_bool(self.strike);
    }

    pub(crate) fn read(r: &mut BitReader<'_>) -> Self {
        Self {
            x: r.read_bits(X_BITS),
            s: r.read_bits(S_BITS),
            h: r.read_bits(H_BITS),
            yaw: r.read_bits(YAW_BITS),
            pitch: r.read_bits(PITCH_BITS),
            speed: r.read_bits(SPEED_BITS),
            grounded: r.read_bool(),
            running: r.read_bool(),
            ride: r.read_bits(RIDE_BITS) as u8,
            strike: r.read_bool(),
        }
    }
}

/// Client → server: the pilot's own pose on foot. `seq` counts up (wrapping), so the server
/// keeps only the newest of reordered packets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PosePacket {
    pub seq: u16,
    pub pose: PersonPose,
}

impl PosePacket {
    pub fn encode(&self, buf: &mut [u8]) -> Option<usize> {
        let mut w = BitWriter::new(buf);
        w.write_bits(PacketKind::Pose as u32, PACKET_KIND_BITS);
        w.write_u16(self.seq);
        w.write_bits(u32::from(self.pose.floor.min(FLOORS - 1)), FLOOR_BITS);
        self.pose.write_body(&mut w);
        (!w.overflowed()).then(|| w.bytes_written())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut r = BitReader::new(bytes);
        if r.read_bits(PACKET_KIND_BITS) != PacketKind::Pose as u32 {
            return Err(DecodeError::WrongKind);
        }
        let seq = r.read_u16();
        let floor = r.read_bits(FLOOR_BITS) as u8;
        let pose = PersonPose::read_body(&mut r, floor);
        if r.overflowed() {
            return Err(DecodeError::Truncated);
        }
        if floor >= FLOORS {
            return Err(DecodeError::Invalid);
        }
        Ok(Self { seq, pose })
    }
}

/// Server → client: the sector's tick as this was sent, and the people on the viewer's floor near
/// them (none in the bay, or alone). People follow the header until the bits run out.
pub struct PlazaWriter<'a> {
    w: BitWriter<'a>,
    count: usize,
}

impl<'a> PlazaWriter<'a> {
    /// `tick`: the sector's last tick; `floor`: the viewer's floor, if they're on foot:
    /// on the base's deck ([`BASE_DECK`]) or in the ring's town ([`RING_DECK`]).
    pub fn new(buf: &'a mut [u8], tick: u32, floor: Option<u8>) -> Self {
        let mut w = BitWriter::with_limit(buf, MAX_DATAGRAM);
        w.write_bits(PacketKind::Plaza as u32, PACKET_KIND_BITS);
        w.write_u32(tick);
        w.write_bool(floor.is_some());
        w.write_bits(u32::from(floor.unwrap_or(0).min(FLOORS - 1)), FLOOR_BITS);
        Self { w, count: 0 }
    }

    /// Adds a person (their session's id, how long ago their pose was heard, s, and the pose with
    /// their heat): false once full.
    pub fn push(&mut self, id: u16, age: f32, pose: &PersonPose) -> bool {
        if self.count >= MAX_PEOPLE || self.w.bits_remaining() < PERSON_BITS as usize {
            return false;
        }
        self.w.write_bits(u32::from(id), PERSON_ID_BITS);
        self.w.write_bits(unit(age, 0.0, 0.64, AGE_BITS), AGE_BITS);
        pose.write_body(&mut self.w);
        self.w.write_bits(u32::from(pose.heat.min(MAX_HEAT)), HEAT_BITS);
        self.count += 1;
        true
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The datagram's length.
    pub fn finish(self) -> usize {
        self.w.bytes_written()
    }
}

/// Reads a plaza datagram: its header, then [`PlazaReader::next_person`] until `None`.
pub struct PlazaReader<'a> {
    r: BitReader<'a>,
    pub tick: u32,
    pub floor: Option<u8>,
}

impl<'a> PlazaReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        let mut r = BitReader::new(bytes);
        if r.read_bits(PACKET_KIND_BITS) != PacketKind::Plaza as u32 {
            return Err(DecodeError::WrongKind);
        }
        let tick = r.read_u32();
        let city = r.read_bool();
        let floor = r.read_bits(FLOOR_BITS) as u8;
        if r.overflowed() {
            return Err(DecodeError::Truncated);
        }
        if floor >= FLOORS {
            return Err(DecodeError::Invalid);
        }
        Ok(Self { r, tick, floor: city.then_some(floor) })
    }

    /// The next person: their session's id, how long before the tick their pose was heard (s),
    /// and the pose (with their heat).
    pub fn next_person(&mut self) -> Option<(u16, f32, PersonPose)> {
        let floor = self.floor?;
        if self.r.bits_remaining() < PERSON_BITS as usize {
            return None;
        }
        let id = self.r.read_bits(PERSON_ID_BITS) as u16;
        let age = ununit(self.r.read_bits(AGE_BITS), 0.0, 0.64, AGE_BITS);
        let mut pose = PersonPose::read_body(&mut self.r, floor);
        pose.heat = (self.r.read_bits(HEAT_BITS) as u8).min(MAX_HEAT);
        (!self.r.overflowed()).then_some((id, age, pose))
    }
}

const _: () = assert!(PLAZA_HEADER_BITS as usize + MAX_PEOPLE * PERSON_BITS as usize <= MAX_DATAGRAM * 8);

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(i: u32) -> PersonPose {
        let f = i as f32;
        PersonPose {
            floor: (i % 2) as u8,
            x: -950.0 + f * 37.37,
            s: 12.5 + f * 63.11,
            h: -2.0 + (f * 4.7) % 200.0,
            yaw: (f * 0.73) % TAU,
            pitch: -1.2 + (f * 0.05) % 2.4,
            speed: (f * 0.37) % 12.0,
            grounded: i.is_multiple_of(2),
            running: i.is_multiple_of(3),
            ride: (i % 3) as u8,
            strike: i.is_multiple_of(5),
            heat: (i % 6) as u8,
        }
    }

    fn close(a: &PersonPose, b: &PersonPose) {
        let [dx, ds, dh, dyaw] = PersonPose::STEP;
        assert!((a.x - b.x).abs() <= dx * 0.5 + 1e-3, "x {} {}", a.x, b.x);
        assert!((a.s - b.s).abs() <= ds * 0.5 + 1e-3, "s {} {}", a.s, b.s);
        assert!((a.h - b.h).abs() <= dh * 0.5 + 1e-4, "h {} {}", a.h, b.h);
        let dy = wrap(a.yaw - b.yaw);
        assert!(dy.min(TAU - dy) <= dyaw * 0.5 + 1e-4, "yaw {} {}", a.yaw, b.yaw);
        assert!((a.pitch - b.pitch).abs() < 0.007);
        assert!((a.speed - b.speed).abs() < 0.11);
        assert_eq!((a.grounded, a.running, a.ride, a.strike), (b.grounded, b.running, b.ride, b.strike));
    }

    /// The same, and the heat too (what the plaza's datagrams carry).
    fn close_with_heat(a: &PersonPose, b: &PersonPose) {
        close(a, b);
        assert_eq!(a.heat, b.heat);
    }

    #[test]
    fn a_pose_goes_round_within_half_a_step() {
        let mut buf = [0u8; 64];
        for i in 0..50 {
            let p = PosePacket { seq: i as u16 * 977, pose: pose(i) };
            let n = p.encode(&mut buf).unwrap();
            assert_eq!(n, 14, "a pose is 14 bytes");
            let q = PosePacket::decode(&buf[..n]).unwrap();
            assert_eq!((q.seq, q.pose.floor), (p.seq, p.pose.floor));
            close(&q.pose, &p.pose);
            // A client's pose says nothing of its heat: that's the server's to say.
            assert_eq!(q.pose.heat, 0);
        }
    }

    #[test]
    fn a_persons_heat_rides_beside_their_pose() {
        let mut buf = [0u8; MAX_DATAGRAM];
        let mut w = PlazaWriter::new(&mut buf, 42, Some(RING_DECK));
        // Every heat, throwing a blow and not: neither says anything of the other.
        let person = |heat: u8, strike: bool| PersonPose {
            floor: RING_DECK,
            x: -40.0 + f32::from(heat),
            s: 10_995.6,
            strike,
            heat,
            ..PersonPose::default()
        };
        let sent: [PersonPose; 12] = core::array::from_fn(|i| person((i % 6) as u8, i >= 6));
        for (i, p) in sent.iter().enumerate() {
            assert!(w.push(i as u16 + 1, 0.0, p));
        }
        // A heat past the top goes as the top.
        assert!(w.push(99, 0.0, &person(7, false)));
        let n = w.finish();
        let mut r = PlazaReader::new(&buf[..n]).unwrap();
        for p in &sent {
            let (_, _, got) = r.next_person().unwrap();
            close_with_heat(&got, p);
        }
        assert_eq!(r.next_person().unwrap().2.heat, MAX_HEAT);
        assert!(r.next_person().is_none());
    }

    #[test]
    fn forty_eight_people_fit_one_datagram() {
        let mut buf = [0u8; MAX_DATAGRAM];
        let mut w = PlazaWriter::new(&mut buf, 123_456, Some(1));
        // Session ids span the whole of 16 bits (but 0 and 65,535).
        let id = |i: u32| (1 + i * 1_381) as u16;
        for i in 0..MAX_PEOPLE as u32 {
            assert!(w.push(id(i), i as f32 * 0.01, &PersonPose { floor: 1, ..pose(i) }));
        }
        assert!(!w.push(1, 0.0, &pose(0)), "no more than {MAX_PEOPLE}");
        let n = w.finish();
        assert!(n <= 665, "{n} B");
        let mut r = PlazaReader::new(&buf[..n]).unwrap();
        assert_eq!((r.tick, r.floor), (123_456, Some(1)));
        let mut k = 0u32;
        while let Some((got, age, p)) = r.next_person() {
            assert_eq!(got, id(k));
            assert!((age - k as f32 * 0.01).abs() <= 0.006, "{age}");
            close_with_heat(&p, &PersonPose { floor: 1, ..pose(k) });
            k += 1;
        }
        assert_eq!(k, MAX_PEOPLE as u32);
    }

    #[test]
    fn a_person_id_is_a_session_id_to_65_534() {
        let mut buf = [0u8; MAX_DATAGRAM];
        let mut w = PlazaWriter::new(&mut buf, 9, Some(1));
        for id in [1u16, 1_023, 1_024, 40_000, 65_534] {
            assert!(w.push(id, 0.0, &PersonPose { floor: 1, ..pose(3) }));
        }
        let n = w.finish();
        let mut r = PlazaReader::new(&buf[..n]).unwrap();
        let ids: [u16; 5] = core::array::from_fn(|_| r.next_person().unwrap().0);
        assert_eq!(ids, [1, 1_023, 1_024, 40_000, 65_534]);
        assert!(r.next_person().is_none());
    }

    #[test]
    fn the_heartbeat_in_the_bay_carries_only_the_tick() {
        let mut buf = [0u8; 64];
        let w = PlazaWriter::new(&mut buf, 77, None);
        let n = w.finish();
        let mut r = PlazaReader::new(&buf[..n]).unwrap();
        assert_eq!((r.tick, r.floor), (77, None));
        assert!(r.next_person().is_none());
    }

    #[test]
    fn the_base_deck_is_a_floor_poses_and_the_plaza_carry() {
        // Bay Row, by bay 1's airlock: x along the axis, s round the deck.
        let on_deck = PersonPose { floor: BASE_DECK, x: -1_299.5, s: 1_256.6, h: 0.0, ..pose(4) };
        let mut buf = [0u8; 64];
        let n = PosePacket { seq: 9, pose: on_deck }.encode(&mut buf).unwrap();
        let q = PosePacket::decode(&buf[..n]).unwrap();
        assert_eq!(q.pose.floor, BASE_DECK);
        close(&q.pose, &on_deck);
        let mut buf = [0u8; MAX_DATAGRAM];
        let mut w = PlazaWriter::new(&mut buf, 5, Some(BASE_DECK));
        assert!(w.push(3, 0.02, &on_deck));
        let n = w.finish();
        let mut r = PlazaReader::new(&buf[..n]).unwrap();
        assert_eq!(r.floor, Some(BASE_DECK));
        let (id, _, p) = r.next_person().unwrap();
        assert_eq!((id, p.floor), (3, BASE_DECK));
        close(&p, &on_deck);
    }

    #[test]
    fn the_rings_floor_is_a_floor_all_the_way_round_it() {
        // The town: x across the ring (±1,000 m), s round it (18.85 km), at the base deck's own steps.
        for (i, (x, s)) in
            [(-999.0f32, 0.5f32), (0.0, 10_995.6), (37.5, 18_849.0), (998.2, 9_424.8)].into_iter().enumerate()
        {
            let in_town = PersonPose { floor: RING_DECK, x, s, h: 0.0, ride: RIDE_CAR, ..pose(i as u32) };
            let mut buf = [0u8; 64];
            let n = PosePacket { seq: 3, pose: in_town }.encode(&mut buf).unwrap();
            assert_eq!(n, 14, "a pose is 14 bytes");
            let q = PosePacket::decode(&buf[..n]).unwrap();
            assert_eq!(q.pose.floor, RING_DECK);
            // (Swapped on the wire: each within half of the other field's step.)
            let [dx, ds, ..] = PersonPose::STEP;
            assert!((q.pose.x - x).abs() <= ds * 0.5 + 1e-3 && (q.pose.s - s).abs() <= dx * 0.5 + 1e-3);
            let mut buf = [0u8; MAX_DATAGRAM];
            let mut w = PlazaWriter::new(&mut buf, 5, Some(RING_DECK));
            assert!(w.push(3, 0.02, &in_town));
            let n = w.finish();
            let mut r = PlazaReader::new(&buf[..n]).unwrap();
            assert_eq!(r.floor, Some(RING_DECK));
            let (_, _, p) = r.next_person().unwrap();
            assert!((p.x - x).abs() < 0.01 && (p.s - s).abs() < 0.01 && p.ride == RIDE_CAR, "{p:?}");
        }
    }

    #[test]
    fn decoders_never_panic() {
        let mut seed = 0x9e37_79b9u32;
        let mut buf = [0u8; 256];
        for len in 0..256 {
            for b in buf.iter_mut() {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                *b = seed as u8;
            }
            buf[0] = (buf[0] & 0xf0) | if len % 2 == 0 { 3 } else { 4 };
            let _ = PosePacket::decode(&buf[..len]);
            if let Ok(mut r) = PlazaReader::new(&buf[..len]) {
                while r.next_person().is_some() {}
            }
        }
    }
}
