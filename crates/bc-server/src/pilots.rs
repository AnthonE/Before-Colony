//! Pilots who sign in with a wallet: their records, which session each is flying in, and the
//! resume tokens that let them reconnect without signing again.
//!
//! Records go through a [`PilotStore`]: in memory ([`MemoryStore`]), or a JSON file per pilot in
//! the server's data directory ([`FileStore`], `--data-dir`); a Redis or Mongo store implements
//! the same two methods, and a [`PilotRecord`] is plain serde data so it can be kept as-is. None
//! of this is on the sector's hot path: sessions call it around the handshake and teardown, and
//! when their hangar changes.
//!
//! A signed-in pilot who leaves stays in the sector, asleep in the cockpit: the record keeps which
//! suit. Sleepers live as long as this server run, and so does the news of what became of one
//! (destroyed, or cleared for room), kept here until its pilot is back. Under survival rules, one
//! left in a landmark's hide spot outlives the run: the record keeps where it is and what it
//! carries ([`ParkedSuit`]), and the next run puts it back there before anyone connects.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bc_econ::Hangar;
use bc_proto::auth::{PlayerId, TOKEN_BYTES};
use bc_proto::control::RejectReason;
use bc_proto::{CARGO_KINDS, Faction, FrameId, Part, PilotKind};
use bc_sim::content::landmarks::LANDMARKS_VERSION;
use bc_sim::content::{Grade, Kits, Modules, Systems};
use bc_sim::sim::{Homecoming, ParkRecord};
use futures::future::BoxFuture;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, oneshot};

/// The form a pilot is keyed by: their id as Elo Pros writes it (`0x…` lowercase; base58 as it is).
pub fn key(address: &PlayerId) -> String {
    address.as_str().to_string()
}

/// `0x1234…abcd` (or `GmaDrp…EGB`'s like), for logs and `/status`.
pub fn short(address: &PlayerId) -> String {
    let k = key(address);
    format!("{}…{}", &k[..6], &k[k.len() - 4..])
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Where a pilot's suit sleeps while they're away: its entity slot and generation in this server
/// run's sector (a restarted server's suits are gone).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sleeper {
    /// The server run it belongs to.
    pub run: u64,
    pub suit: u16,
    pub generation: u16,
    pub since_unix: u64,
}

/// The drones' side as a parked suit's record from before 2026-10-14 names it: it reads
/// pre-rename saves, and is never written.
const OLD_ALMAGEST_SIDE: &str = "oz";

/// A suit its pilot left asleep in a landmark's hide spot (survival): where it is and what it
/// carries, so that the next server run can put it back there
/// ([`GameShared::restore_parked`](crate::net::game::GameShared::restore_parked)).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParkedSuit {
    /// The landmarks it was left on (`LANDMARKS_VERSION`): if they've changed since, the colony's
    /// tugs bring the suit in instead.
    pub landmarks_version: u16,
    pub landmark: u8,
    /// Its origin and attitude in the landmark's frame, and how high it stands (m: on its feet,
    /// or crouched).
    pub local: [f32; 3],
    pub rot: [f32; 4],
    pub stance: f32,
    /// The frame (a slug), the side it flies for, and who flies it (`human` or `agent`).
    pub frame: String,
    pub faction: String,
    #[serde(default)]
    pub pilot: String,
    /// Armour per part as a fraction of the frame's, the weapons fitted (a bit per mount), the
    /// rounds loaded, the tank (kg), the hold (kg per cargo kind) and the bounties earned.
    pub parts: [f32; Part::COUNT],
    pub mounts: u8,
    pub ammo: [u16; 3],
    pub propellant: f32,
    pub cargo_kg: [u16; CARGO_KINDS],
    pub bounty: u32,
    pub since_unix: u64,
    /// The sector tick it was recorded at, in the server run of the record's sleeper: a later
    /// record of the suit (it was hit since) replaces an earlier one, never the other way round.
    #[serde(default)]
    pub tick: u32,
    /// Wear and tear: the state of the systems inside its parts, and the modules fitted (the
    /// sector's own encodings, `Systems` and `Modules`).
    #[serde(default)]
    pub systems: u32,
    #[serde(default)]
    pub modules: u32,
    /// The consumables in its rack (`bc_sim::content::Kits`).
    #[serde(default)]
    pub kits: u8,
    /// The propellant's grade (`bc_sim::content::Grade`'s code: 0, as records before it had, is
    /// Standard).
    #[serde(default)]
    pub grade: u8,
}

impl ParkedSuit {
    /// The sector's record of a suit left in a hide spot, as it's kept.
    pub fn new(rec: &ParkRecord, since_unix: u64) -> Self {
        let h = &rec.home;
        Self {
            landmarks_version: LANDMARKS_VERSION,
            landmark: rec.landmark,
            local: rec.local.to_array(),
            rot: rec.rot.to_array(),
            stance: rec.stance,
            frame: rec.frame.slug().to_string(),
            faction: faction_slug(rec.faction).to_string(),
            pilot: if rec.pilot == PilotKind::Agent { "agent" } else { "human" }.to_string(),
            parts: h.parts,
            mounts: h.mounts,
            ammo: h.ammo,
            propellant: h.propellant,
            cargo_kg: h.cargo_kg,
            bounty: h.bounty,
            since_unix,
            tick: 0,
            systems: h.systems.0,
            modules: h.modules.0,
            kits: h.kits.0,
            grade: h.grade as u8,
        }
    }

    /// The record to give the sector, if it names a frame and a side there are.
    pub fn record(&self) -> Option<ParkRecord> {
        let frame = FrameId::from_slug(&self.frame)?;
        let faction = match self.faction.as_str() {
            // Nobody flies for the drones' side (`net::game`'s `side`): one kept from before that
            // was so comes back for the Colonies (as does a record from before 2026-10-14).
            s if s == OLD_ALMAGEST_SIDE => Faction::Colonies,
            "almagest" | "colonies" => Faction::Colonies,
            "alliance" => Faction::Alliance,
            _ => return None,
        };
        Some(ParkRecord {
            landmark: self.landmark,
            local: Vec3::from_array(self.local),
            rot: Quat::from_array(self.rot),
            stance: self.stance,
            frame,
            faction,
            pilot: if self.pilot == "agent" { PilotKind::Agent } else { PilotKind::Human },
            home: Homecoming {
                frame,
                parts: self.parts,
                mounts: self.mounts,
                ammo: self.ammo,
                propellant: self.propellant,
                grade: Grade::from_code(self.grade),
                cargo_kg: self.cargo_kg,
                held: None,
                bounty: self.bounty,
                systems: Systems(self.systems),
                modules: Modules(self.modules),
                kits: Kits(self.kits),
                usage: Default::default(),
            },
        })
    }
}

fn faction_slug(f: Faction) -> &'static str {
    match f {
        Faction::Almagest => "almagest",
        Faction::Colonies => "colonies",
        Faction::Alliance => "alliance",
    }
}

/// What happened to a sleeping suit, to tell its pilot when they're back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Shot down (`by`: who, if they were a pilot).
    Destroyed { by: String },
    /// Cleared to make room, or the server restarted.
    Lost,
}

/// What the sector said of a pilot's suit left in a hide spot, for their record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParkNews {
    /// It's gone (destroyed, or cleared for room): the next server run mustn't put it back.
    Gone { suit: (u16, u16) },
    /// It was hit at sector tick `tick`: what's left of it is what the next run puts back.
    Hit { suit: (u16, u16), tick: u32, rec: ParkRecord },
}

impl ParkNews {
    /// The suit (entity slot, generation).
    pub fn suit(&self) -> (u16, u16) {
        match *self {
            ParkNews::Gone { suit } | ParkNews::Hit { suit, .. } => suit,
        }
    }
}

/// Everything kept about a signed-in pilot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PilotRecord {
    /// Lowercase `0x…` wallet address: the key.
    pub address: String,
    pub name: String,
    /// The frame last flown (a slug).
    pub frame: String,
    /// Credits from salvage, kept across sessions.
    pub credits: u32,
    /// The suit asleep in the sector, if any.
    pub sleeper: Option<Sleeper>,
    pub created_unix: u64,
    pub seen_unix: u64,
    /// Survival: the pilot's hangar bay (credits, stores, the suit, the stations' queues). None
    /// until they first come in, when they get the starter kit.
    #[serde(default)]
    pub hangar: Option<Hangar>,
    /// Survival: the suit asleep in a landmark's hide spot, kept for the next server run.
    #[serde(default)]
    pub parked: Option<ParkedSuit>,
    /// Survival: the pilot's body on the wall clock (`bc_econ::body`), kept asleep. An old record
    /// wakes an Arrival.
    #[serde(default)]
    pub body: bc_econ::body::Body,
    /// Survival: where on the ring's town's floor they were when they left it by logging out down
    /// there: they wake there (`docs/FREE_ROAM.md`, O1). None if they left from anywhere else (the
    /// bay, up a lift, their suit), or the record's older than that: they wake in the bay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub town: Option<TownSpot>,
    /// How much the Watch wanted them when they left (its heat's points, `bc_sim::colony::watch`):
    /// it's waiting when they're back, cooled by the time they were away (`seen_unix` on). A reload
    /// doesn't clear it.
    #[serde(default, skip_serializing_if = "cold")]
    pub heat: f32,
}

fn cold(heat: &f32) -> bool {
    *heat <= 0.0
}

/// A spot on the ring's town's floor, as the plaza has a pilot there: `x` across the ring, `s` round
/// the ring's deck (`bc_sim::colony::deck`'s), m.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TownSpot {
    pub x: f32,
    pub s: f32,
}

/// Where a pilot who left the town at `spot` wakes there (`bc_sim::colony::town::wake_spot`: the
/// spot, out of any wall; else at the nearest Watch station's door), as the place's wake tells the
/// client (the spot packed: `town::pack_spot`), and where the plaza has them come in: `(s, x)` on the ring's
/// deck.
pub fn town_wake(spot: TownSpot) -> (bc_econ::wire::Wake, (f32, f32)) {
    use bc_sim::colony::town;
    let (px, pt) = town::wake_spot(spot.x, town::town_t(spot.s));
    let (x, t) = town::unpack_spot((px, pt));
    (bc_econ::wire::Wake { s: pt, x: px }, (town::deck_s(t), x))
}

impl PilotRecord {
    pub fn new(address: &PlayerId) -> Self {
        let now = unix_now();
        Self {
            address: key(address),
            name: String::new(),
            frame: String::new(),
            credits: 0,
            sleeper: None,
            created_unix: now,
            seen_unix: now,
            hangar: None,
            parked: None,
            body: bc_econ::body::Body::default(),
            town: None,
            heat: 0.0,
        }
    }
}

/// Where pilot records live.
pub trait PilotStore: Send + Sync {
    fn load(&self, address: &str) -> BoxFuture<'_, anyhow::Result<Option<PilotRecord>>>;
    fn save(&self, record: PilotRecord) -> BoxFuture<'_, anyhow::Result<()>>;
    /// Every record (at boot: for the suits left out there).
    fn all(&self) -> BoxFuture<'_, anyhow::Result<Vec<PilotRecord>>>;
}

/// Records in memory: gone when the server stops.
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, PilotRecord>>);

impl PilotStore for MemoryStore {
    fn load(&self, address: &str) -> BoxFuture<'_, anyhow::Result<Option<PilotRecord>>> {
        let found = self.0.lock().ok().and_then(|m| m.get(address).cloned());
        Box::pin(async move { Ok(found) })
    }

    fn save(&self, record: PilotRecord) -> BoxFuture<'_, anyhow::Result<()>> {
        if let Ok(mut m) = self.0.lock() {
            m.insert(record.address.clone(), record);
        }
        Box::pin(async { Ok(()) })
    }

    fn all(&self) -> BoxFuture<'_, anyhow::Result<Vec<PilotRecord>>> {
        let all = self.0.lock().map(|m| m.values().cloned().collect()).unwrap_or_default();
        Box::pin(async move { Ok(all) })
    }
}

/// Records as JSON files, one per pilot, in a directory: they outlive the server.
pub struct FileStore {
    dir: std::path::PathBuf,
}

impl FileStore {
    /// Keeps records in `dir` (made if it isn't there).
    pub fn new(dir: impl Into<std::path::PathBuf>) -> anyhow::Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    fn path(&self, address: &str) -> anyhow::Result<std::path::PathBuf> {
        anyhow::ensure!(is_key(address), "not a pilot key: {address:?}");
        Ok(self.dir.join(format!("{address}.json")))
    }
}

/// Keys are `0x` and 40 hex digits: nothing else becomes a file name.
fn is_key(address: &str) -> bool {
    PlayerId::parse(address).is_some()
}

impl PilotStore for FileStore {
    fn load(&self, address: &str) -> BoxFuture<'_, anyhow::Result<Option<PilotRecord>>> {
        let path = self.path(address);
        Box::pin(async move {
            let path = path?;
            tokio::task::spawn_blocking(move || match std::fs::read(&path) {
                Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            })
            .await?
        })
    }

    fn save(&self, record: PilotRecord) -> BoxFuture<'_, anyhow::Result<()>> {
        let path = self.path(&record.address);
        Box::pin(async move {
            let path = path?;
            let bytes = serde_json::to_vec_pretty(&record)?;
            tokio::task::spawn_blocking(move || write_atomically(&path, &bytes)).await?
        })
    }

    fn all(&self) -> BoxFuture<'_, anyhow::Result<Vec<PilotRecord>>> {
        let dir = self.dir.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let mut all = Vec::new();
                for entry in std::fs::read_dir(&dir)? {
                    let path = entry?.path();
                    let key = path.file_stem().and_then(|k| k.to_str()).filter(|k| is_key(k));
                    let key = key.and_then(PlayerId::parse);
                    let Some(key) = key.filter(|_| path.extension().is_some_and(|e| e == "json")) else {
                        continue;
                    };
                    // One unreadable record keeps nobody else's suit from coming back.
                    match std::fs::read(&path).map_err(anyhow::Error::from).and_then(|bytes| {
                        serde_json::from_slice::<PilotRecord>(&bytes).map_err(anyhow::Error::from)
                    }) {
                        Ok(r) => all.push(r),
                        Err(e) => tracing::warn!(address = %short(&key), "pilot store: {e}"),
                    }
                }
                Ok(all)
            })
            .await?
        })
    }
}

/// Writes `bytes` to `path` so that a reader sees the old file or the new one, never half of it.
pub fn write_atomically(path: &std::path::Path, bytes: &[u8]) -> anyhow::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// A pilot's live session.
struct Online {
    session: u64,
    /// Tells the session another one took over.
    kick: Option<oneshot::Sender<()>>,
    /// Signalled when the session has torn down.
    gone: Arc<Notify>,
    /// News of the pilot's suit left in a hide spot that came while the session was live, for
    /// their record once it has saved its own ([`Pilots::release`]).
    pending: Vec<ParkNews>,
}

struct Token {
    address: PlayerId,
    /// `None` while its session is live; once it ends, the token lasts [`Pilots::ttl`].
    expires: Option<Instant>,
    /// The pilot has signed in again since: it signs nobody in, and says why until it expires.
    replaced: bool,
}

/// The server's pilots.
pub struct Pilots {
    pub store: Arc<dyn PilotStore>,
    /// Identifies this server run (a sleeper from another run is gone).
    pub run: u64,
    online: Mutex<HashMap<PlayerId, Online>>,
    tokens: Mutex<HashMap<[u8; TOKEN_BYTES], Token>>,
    /// Signed-in pilots' suits, flying or asleep, by (entity slot, generation); and what became of
    /// sleepers nobody was bound to yet (a suit put back at boot, gone as it came back), for
    /// [`Pilots::bind_restored`].
    suits: Mutex<BoundSuits>,
    /// One change at a time to a record's suit left in a hide spot ([`Pilots::apply_park_news`]).
    park_lock: tokio::sync::Mutex<()>,
    /// What became of pilots' sleepers while they were away, until they're back.
    news: Mutex<HashMap<PlayerId, Fate>>,
    next_session: AtomicU64,
    ttl: Duration,
}

#[derive(Default)]
struct BoundSuits {
    by_suit: HashMap<(u16, u16), PlayerId>,
    unbound_fates: HashMap<(u16, u16), Fate>,
}

/// Fates of unbound sleepers kept at most (there are only ever a few, at boot).
const UNBOUND_FATES: usize = 256;

/// A claimed pilot: this session is theirs until [`Pilots::release`].
pub struct Claim {
    pub address: PlayerId,
    pub session: u64,
    /// Fires when a newer session takes the pilot over.
    pub kicked: oneshot::Receiver<()>,
}

/// How long a session being taken over gets to tear down.
const TAKEOVER_WAIT: Duration = Duration::from_secs(5);

impl Pilots {
    pub fn new(store: Arc<dyn PilotStore>, ttl: Duration) -> Self {
        let mut run = [0u8; 8];
        let _ = getrandom::fill(&mut run);
        Self {
            store,
            run: u64::from_le_bytes(run),
            online: Mutex::new(HashMap::new()),
            tokens: Mutex::new(HashMap::new()),
            suits: Mutex::new(BoundSuits::default()),
            park_lock: tokio::sync::Mutex::new(()),
            news: Mutex::new(HashMap::new()),
            next_session: AtomicU64::new(1),
            ttl,
        }
    }

    /// Makes this session the pilot's, taking over (and waiting out) any older one. A window left
    /// with an older token can't take them back with it from here on, and is told why.
    pub async fn claim(&self, address: PlayerId) -> Claim {
        if let Ok(mut tokens) = self.tokens.lock() {
            Self::replace_tokens(&mut tokens, address, self.ttl);
        }
        let mut carried = Vec::new();
        loop {
            let waiting = {
                let Ok(mut online) = self.online.lock() else { break };
                match online.get_mut(&address) {
                    Some(o) => {
                        if let Some(kick) = o.kick.take() {
                            let _ = kick.send(());
                        }
                        Some(o.gone.clone())
                    }
                    None => None,
                }
            };
            let Some(gone) = waiting else { break };
            if tokio::time::timeout(TAKEOVER_WAIT, gone.notified()).await.is_err() {
                // It didn't go in time: it's forgotten either way (what it was keeping isn't).
                if let Ok(mut online) = self.online.lock() {
                    carried.extend(online.remove(&address).map(|o| o.pending).unwrap_or_default());
                }
            }
        }
        let (tx, rx) = oneshot::channel();
        let session = self.next_session.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut online) = self.online.lock() {
            let gone = Arc::new(Notify::new());
            online.insert(address, Online { session, kick: Some(tx), gone, pending: carried });
        }
        Claim { address, session, kicked: rx }
    }

    /// The session ended: the pilot is free, and their token starts to age. The news of their
    /// suit left in a hide spot that came while it was live, for [`Pilots::apply_park_news`] (the
    /// session has saved the record it had by now).
    pub fn release(&self, claim_address: PlayerId, session: u64) -> Vec<ParkNews> {
        let mut pending = Vec::new();
        if let Ok(mut online) = self.online.lock()
            && online.get(&claim_address).is_some_and(|o| o.session == session)
            && let Some(o) = online.remove(&claim_address)
        {
            o.gone.notify_one();
            pending = o.pending;
        }
        if let Ok(mut tokens) = self.tokens.lock() {
            let expires = Some(Instant::now() + self.ttl);
            for t in tokens.values_mut().filter(|t| t.address == claim_address && t.expires.is_none()) {
                t.expires = expires;
            }
        }
        pending
    }

    /// Whether the pilot is flying right now.
    pub fn is_online(&self, address: &PlayerId) -> bool {
        self.online.lock().is_ok_and(|o| o.contains_key(address))
    }

    /// The pilot's tokens stop working. The latest is remembered as replaced for `ttl`, so whoever
    /// comes back on it hears that ([`Pilots::redeem`]); one of each pilot's at most.
    fn replace_tokens(tokens: &mut HashMap<[u8; TOKEN_BYTES], Token>, address: PlayerId, ttl: Duration) {
        let now = Instant::now();
        tokens.retain(|_, t| t.expires.is_none_or(|e| e > now));
        if tokens.values().any(|t| t.address == address && !t.replaced) {
            tokens.retain(|_, t| t.address != address || !t.replaced);
        }
        for t in tokens.values_mut().filter(|t| t.address == address && !t.replaced) {
            (t.replaced, t.expires) = (true, Some(now + ttl));
        }
    }

    /// A new resume token for a signed-in session (the pilot's older ones stop working).
    pub fn issue_token(&self, address: PlayerId) -> [u8; TOKEN_BYTES] {
        let mut token = [0u8; TOKEN_BYTES];
        let _ = getrandom::fill(&mut token);
        if let Ok(mut tokens) = self.tokens.lock() {
            Self::replace_tokens(&mut tokens, address, self.ttl);
            tokens.insert(token, Token { address, expires: None, replaced: false });
        }
        token
    }

    /// The pilot a resume token belongs to, if it's still good (used once: the session issues a new
    /// one); else what to tell whoever sent it.
    pub fn redeem(&self, token: &[u8; TOKEN_BYTES]) -> Result<PlayerId, RejectReason> {
        const EXPIRED: RejectReason = RejectReason::ResumeExpired;
        let mut tokens = self.tokens.lock().map_err(|_| EXPIRED)?;
        let t = tokens.get(token).ok_or(EXPIRED)?;
        let (address, good) = (t.address, t.expires.is_none_or(|e| e > Instant::now()));
        if good && t.replaced {
            return Err(RejectReason::TakenOver);
        }
        tokens.remove(token);
        if good { Ok(address) } else { Err(EXPIRED) }
    }

    /// The pilot flies (or sleeps in) this suit.
    pub fn bind_suit(&self, suit: (u16, u16), address: PlayerId) {
        if let Ok(mut suits) = self.suits.lock() {
            suits.by_suit.insert(suit, address);
        }
    }

    /// The pilot sleeps in this suit, put back at boot; unless the sector has said it's gone
    /// already (before anyone was bound to it, [`Pilots::sleeper_gone`]): then, what became of it.
    pub fn bind_restored(&self, suit: (u16, u16), address: PlayerId) -> Result<(), Fate> {
        let Ok(mut suits) = self.suits.lock() else { return Ok(()) };
        match suits.unbound_fates.remove(&suit) {
            Some(fate) => Err(fate),
            None => {
                suits.by_suit.insert(suit, address);
                Ok(())
            }
        }
    }

    /// Whose suit this is, flying or asleep.
    pub fn suit_owner(&self, suit: (u16, u16)) -> Option<PlayerId> {
        self.suits.lock().ok()?.by_suit.get(&suit).copied()
    }

    /// The suit is gone: whose it was, if anyone's.
    pub fn suit_gone(&self, suit: (u16, u16)) -> Option<PlayerId> {
        self.suits.lock().ok()?.by_suit.remove(&suit)
    }

    /// The sleeper `suit` is gone (`fate`): whose it was. If it's nobody's yet, the fate is kept
    /// for whoever is bound to it next ([`Pilots::bind_restored`]).
    pub fn sleeper_gone(&self, suit: (u16, u16), fate: Fate) -> Option<PlayerId> {
        let mut suits = self.suits.lock().ok()?;
        let owner = suits.by_suit.remove(&suit);
        if owner.is_none() {
            if suits.unbound_fates.len() >= UNBOUND_FATES {
                suits.unbound_fates.clear();
            }
            suits.unbound_fates.insert(suit, fate);
        }
        owner
    }

    /// News for a pilot who's away (the latest replaces any before it).
    pub fn tell(&self, address: PlayerId, fate: Fate) {
        if let Ok(mut news) = self.news.lock() {
            news.insert(address, fate);
        }
    }

    /// The news waiting for a pilot, taken.
    pub fn take_news(&self, address: &PlayerId) -> Option<Fate> {
        self.news.lock().ok()?.remove(address)
    }

    pub async fn load_or_new(&self, address: &PlayerId) -> PilotRecord {
        match self.store.load(&key(address)).await {
            Ok(Some(r)) => r,
            Ok(None) => PilotRecord::new(address),
            Err(e) => {
                tracing::warn!("pilot store: {e}");
                PilotRecord::new(address)
            }
        }
    }

    pub async fn save(&self, record: PilotRecord) {
        if let Err(e) = self.store.save(record).await {
            tracing::warn!("pilot store: {e}");
        }
    }

    /// News of a pilot's suit left in a hide spot, for their record: one gone isn't put back by
    /// the next server run, and one hit is put back as it is now. While the pilot's session is
    /// live it's kept for when it ends ([`Pilots::release`]): a session about to save the record
    /// it has would undo it, and one coming in forgets the suit anyway. Nothing if the record's
    /// suit isn't that one, or it already has something newer.
    pub async fn apply_park_news(&self, address: PlayerId, news: ParkNews) {
        let _one = self.park_lock.lock().await;
        if !self.unless_online(address, news) {
            return;
        }
        let mut r = match self.store.load(&key(&address)).await {
            Ok(Some(r)) => r,
            Ok(None) => return,
            Err(e) => {
                tracing::warn!("pilot store: {e}");
                return;
            }
        };
        let suit = news.suit();
        let theirs = r.sleeper.is_some_and(|s| s.run == self.run && (s.suit, s.generation) == suit);
        let Some(kept) = r.parked.as_ref().filter(|_| theirs) else { return };
        match news {
            ParkNews::Gone { .. } => {
                r.parked = None;
                tracing::info!(address = %short(&address), suit = suit.0, "hidden suit gone: not kept");
            }
            ParkNews::Hit { tick, rec, .. } => {
                if tick <= kept.tick {
                    return;
                }
                r.parked = Some(ParkedSuit { tick, ..ParkedSuit::new(&rec, kept.since_unix) });
            }
        }
        // A session that started meanwhile has the record now.
        if self.unless_online(address, news) {
            self.save(r).await;
        }
    }

    /// `true` if the pilot isn't flying; else the news is kept for when their session ends.
    fn unless_online(&self, address: PlayerId, news: ParkNews) -> bool {
        let Ok(mut online) = self.online.lock() else { return true };
        match online.get_mut(&address) {
            Some(o) => {
                o.pending.push(news);
                false
            }
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bc_proto::auth::Address;

    fn id(k: u8) -> PlayerId {
        PlayerId::from(Address([k; 20]))
    }

    fn pilots() -> Pilots {
        Pilots::new(Arc::new(MemoryStore::default()), Duration::from_millis(200))
    }

    #[tokio::test]
    async fn a_second_session_takes_over_the_first() {
        let p = Arc::new(pilots());
        let a = id(1);
        let first = p.claim(a).await;
        let p2 = p.clone();
        // The first session tears down when kicked.
        let watcher = tokio::spawn(async move {
            let _ = first.kicked.await;
            p2.release(a, first.session);
        });
        let second = p.claim(a).await;
        watcher.await.unwrap();
        assert!(p.is_online(&a));
        assert_ne!(second.session, 1);
        p.release(a, second.session);
        assert!(!p.is_online(&a));
    }

    #[tokio::test]
    async fn a_session_that_will_not_go_is_forgotten() {
        let p = pilots();
        let a = id(2);
        let _stuck = p.claim(a).await;
        let started = Instant::now();
        let _second = p.claim(a).await;
        assert!(started.elapsed() >= TAKEOVER_WAIT - Duration::from_millis(50));
    }

    #[tokio::test]
    async fn tokens_work_once_and_age_after_the_session() {
        let p = pilots();
        let a = id(3);
        let claim = p.claim(a).await;
        let t1 = p.issue_token(a);
        let t2 = p.issue_token(a);
        assert_eq!(p.redeem(&t1), Err(RejectReason::TakenOver), "a newer token replaced it");
        p.release(a, claim.session);
        assert_eq!(p.redeem(&t2), Ok(a));
        assert_eq!(p.redeem(&t2), Err(RejectReason::ResumeExpired), "used once");
        let claim = p.claim(a).await;
        let t3 = p.issue_token(a);
        p.release(a, claim.session);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(p.redeem(&t3), Err(RejectReason::ResumeExpired), "expired");
    }

    /// A window that lost its link as its pilot signed in elsewhere, so never heard the goodbye,
    /// comes back on its token: told so from the moment the other has the pilot, for as long as the
    /// token would have lasted, and it takes nobody's place.
    #[tokio::test]
    async fn a_token_replaced_says_so_until_it_would_have_expired() {
        let p = pilots();
        let (a, b) = (id(8), id(9));
        let first = p.claim(a).await;
        let old = p.issue_token(a);
        let others = p.issue_token(b);
        p.release(a, first.session);
        let second = p.claim(a).await;
        assert_eq!(p.redeem(&old), Err(RejectReason::TakenOver), "before the new session has its token");
        let new = p.issue_token(a);
        assert_eq!(p.redeem(&old), Err(RejectReason::TakenOver));
        assert_eq!(p.redeem(&old), Err(RejectReason::TakenOver), "however often it's asked");
        p.release(a, second.session);
        assert_eq!((p.redeem(&new), p.redeem(&others)), (Ok(a), Ok(b)));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(p.redeem(&old), Err(RejectReason::ResumeExpired));
        // However many times they sign in, one is remembered.
        for _ in 0..5 {
            p.issue_token(a);
        }
        assert_eq!(p.tokens.lock().unwrap().values().filter(|t| t.address == a).count(), 2);
    }

    #[test]
    fn a_sleepers_end_is_news_for_its_pilot() {
        let p = pilots();
        let a = id(5);
        p.bind_suit((12, 3), a);
        assert_eq!(p.suit_gone((12, 2)), None, "another occupant of the slot");
        assert_eq!(p.suit_gone((12, 3)), Some(a));
        assert_eq!(p.suit_gone((12, 3)), None, "once");
        p.tell(a, Fate::Destroyed { by: "Viktor".into() });
        assert_eq!(p.take_news(&a), Some(Fate::Destroyed { by: "Viktor".into() }));
        assert_eq!(p.take_news(&a), None);
    }

    #[tokio::test]
    async fn records_survive_the_server_in_files() {
        let dir = std::env::temp_dir().join(format!("bc-pilots-{}", std::process::id()));
        let store = FileStore::new(&dir).unwrap();
        let a = id(6);
        let mut r = PilotRecord::new(&a);
        r.hangar = Some(Hangar::starter());
        store.save(r.clone()).await.unwrap();
        // Another server run, the same directory.
        let again = FileStore::new(&dir).unwrap();
        assert_eq!(again.load(&key(&a)).await.unwrap(), Some(r));
        assert_eq!(again.load(&key(&id(7))).await.unwrap(), None);
        assert!(again.load("../etc/passwd").await.is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_solana_wallets_and_an_accounts_records_keep_their_spelling() {
        let dir = std::env::temp_dir().join(format!("bc-pilots-sol-{}", std::process::id()));
        let store = FileStore::new(&dir).unwrap();
        for text in ["GmaDrppBC7P5ARKV8g3djiwP89vz1jLK23V2GBjuAEGB", "acct_0123456789abcdef0123"] {
            let a = PlayerId::parse(text).unwrap();
            let r = PilotRecord::new(&a);
            assert_eq!(r.address, text);
            store.save(r.clone()).await.unwrap();
            assert_eq!(store.load(text).await.unwrap(), Some(r));
            assert!(dir.join(format!("{text}.json")).exists());
        }
        assert_eq!(store.all().await.unwrap().len(), 2);
        // Lowercased, a base58 address names nobody.
        assert!(store.load("gmadrppbc7p5arkv8g3djiwp89vz1jlk23v2gbjuaegb").await.is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn every_record_is_listed_but_what_isnt_one() {
        let dir = std::env::temp_dir().join(format!("bc-pilots-all-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = FileStore::new(&dir).unwrap();
        let (a, b) = (PilotRecord::new(&id(8)), PilotRecord::new(&id(9)));
        store.save(a.clone()).await.unwrap();
        store.save(b.clone()).await.unwrap();
        // A torn file and strangers in the directory hold up nobody else's.
        std::fs::write(dir.join(format!("0x{}.json", "0a".repeat(20))), b"{ \"address\": ").unwrap();
        std::fs::write(dir.join("notes.json"), b"{}").unwrap();
        std::fs::write(dir.join(format!("0x{}.tmp", "0b".repeat(20))), b"{}").unwrap();
        let mut all = store.all().await.unwrap();
        all.sort_by(|x, y| x.address.cmp(&y.address));
        assert_eq!(all, [a.clone(), b.clone()]);
        let memory = MemoryStore::default();
        memory.save(a.clone()).await.unwrap();
        assert_eq!(memory.all().await.unwrap(), [a]);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn hidden_antares() -> ParkRecord {
        ParkRecord {
            landmark: 1,
            local: Vec3::new(0.1, 596.0, -0.3),
            rot: Quat::from_xyzw(0.1, 0.7, -0.1, 0.7).normalize(),
            stance: 6.0,
            frame: FrameId::Antares,
            faction: Faction::Alliance,
            pilot: PilotKind::Agent,
            home: Homecoming {
                frame: FrameId::Antares,
                parts: [1.0, 0.8, 0.0, 0.5, 1.0, 0.25],
                mounts: 0b101,
                ammo: [3, 0, 77],
                propellant: 412.5,
                grade: Grade::Refined,
                cargo_kg: [1, 2, 3, 4],
                held: None,
                bounty: 900,
                // Wear and tear comes home too: some systems hurt, a module fitted.
                systems: Systems(0b10_01_00_11),
                modules: Modules(0b0011),
                kits: Kits(0b0110),
                usage: Default::default(),
            },
        }
    }

    #[test]
    fn a_parked_suit_is_kept_as_the_sector_recorded_it() {
        let rec = hidden_antares();
        let mut r = PilotRecord::new(&id(10));
        r.parked = Some(ParkedSuit::new(&rec, 77));
        let again: PilotRecord = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(again, r);
        assert_eq!(again.parked.and_then(|p| p.record()), Some(rec));
        // Records from before suits were kept in hide spots read as keeping none.
        let mut old = serde_json::to_value(PilotRecord::new(&id(10))).unwrap();
        old.as_object_mut().unwrap().remove("parked");
        assert_eq!(serde_json::from_value::<PilotRecord>(old).unwrap().parked, None);
        // A frame or a side there isn't: nothing to put back.
        let odd = ParkedSuit { faction: "nobody".into(), ..ParkedSuit::new(&rec, 77) };
        assert_eq!(odd.record(), None);
        // Nobody flies for the drones' side: one kept from before that comes back for the Colonies.
        let almagest = ParkedSuit { faction: "almagest".into(), ..ParkedSuit::new(&rec, 77) };
        assert_eq!(almagest.record().map(|r| r.faction), Some(Faction::Colonies));
        let old_side = ParkedSuit { faction: OLD_ALMAGEST_SIDE.into(), ..ParkedSuit::new(&rec, 77) };
        assert_eq!(old_side.record().map(|r| r.faction), Some(Faction::Colonies));
    }

    #[test]
    fn where_a_pilot_left_the_town_is_kept_and_they_wake_there_clear_of_its_walls() {
        use bc_sim::colony::town;
        let mut r = PilotRecord::new(&id(14));
        // None kept: none written, and an older record reads as none.
        let none = serde_json::to_value(&r).unwrap();
        assert!(none.get("town").is_none(), "{none}");
        assert_eq!(serde_json::from_value::<PilotRecord>(none).unwrap().town, None);
        let (x, t) = (-60.0, 40.0);
        r.town = Some(TownSpot { x, s: town::deck_s(t) });
        let again: PilotRecord = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(again, r);
        // Woken there: told so in the wake, and come in there.
        let (wake, (s, wx)) = town_wake(r.town.unwrap());
        let (ux, ut) = town::unpack_spot((wake.x, wake.s));
        assert!((ux - x).abs() < 0.05 && (ut - t).abs() < 0.2 && ux == wx && town::deck_s(ut) == s);
        // In a wall: out of it.
        let mut wall = None;
        town::each_block_box(town::BlockId::new(40, 2), &mut |b| wall = wall.or(Some(b)));
        let b = wall.unwrap();
        let (wake, (s, x)) = town_wake(TownSpot { x: b.x0 + 0.5, s: town::deck_s(0.5 * (b.t0 + b.t1)) });
        assert!(town::stands_clear(x, town::town_t(s)), "{wake:?}");
    }

    /// `a`'s record, saying their suit `suit` of this run is asleep in a hide spot as of `tick`.
    async fn left_hidden(p: &Pilots, a: PlayerId, suit: (u16, u16), tick: u32) -> ParkRecord {
        let rec = hidden_antares();
        let mut r = p.load_or_new(&a).await;
        r.sleeper = Some(Sleeper { run: p.run, suit: suit.0, generation: suit.1, since_unix: 50 });
        r.parked = Some(ParkedSuit { tick, ..ParkedSuit::new(&rec, 50) });
        p.save(r).await;
        rec
    }

    async fn parked(p: &Pilots, a: PlayerId) -> Option<ParkedSuit> {
        p.load_or_new(&a).await.parked
    }

    #[tokio::test]
    async fn a_hidden_suit_hit_is_kept_as_it_is_now_and_once_gone_not_at_all() {
        let p = pilots();
        let a = id(11);
        let rec = left_hidden(&p, a, (40, 2), 100).await;
        // Its left arm shot off at tick 130.
        let mut hit = rec;
        hit.home.parts[Part::ArmL as usize] = 0.0;
        p.apply_park_news(a, ParkNews::Hit { suit: (40, 2), tick: 130, rec: hit }).await;
        let kept = parked(&p, a).await.expect("still kept");
        assert_eq!((kept.tick, kept.since_unix), (130, 50));
        assert_eq!(kept.record().map(|r| r.home.parts), Some(hit.home.parts));
        // News older than what's kept, or of another suit, changes nothing.
        p.apply_park_news(a, ParkNews::Hit { suit: (40, 2), tick: 120, rec }).await;
        p.apply_park_news(a, ParkNews::Hit { suit: (41, 2), tick: 140, rec }).await;
        p.apply_park_news(a, ParkNews::Gone { suit: (40, 1) }).await;
        assert_eq!(parked(&p, a).await, Some(kept));
        // Gone: not kept, and nothing said of it after brings it back.
        p.apply_park_news(a, ParkNews::Gone { suit: (40, 2) }).await;
        p.apply_park_news(a, ParkNews::Hit { suit: (40, 2), tick: 150, rec: hit }).await;
        assert_eq!(parked(&p, a).await, None);
    }

    #[tokio::test]
    async fn news_of_a_hidden_suit_waits_for_its_pilots_session_to_end() {
        // The pilot's session is leaving: the sector has put the suit to sleep in a hide spot, and
        // it's destroyed (and hit just before) before the session has saved the record that
        // keeps it. The news waits for the session, and the record it saved doesn't keep it.
        let p = pilots();
        let a = id(12);
        let claim = p.claim(a).await;
        let rec = hidden_antares();
        p.apply_park_news(a, ParkNews::Hit { suit: (40, 2), tick: 130, rec }).await;
        p.apply_park_news(a, ParkNews::Gone { suit: (40, 2) }).await;
        left_hidden(&p, a, (40, 2), 100).await;
        let pending = p.release(a, claim.session);
        assert_eq!(pending.len(), 2);
        assert!(parked(&p, a).await.is_some(), "the session's own save");
        for news in pending {
            p.apply_park_news(a, news).await;
        }
        assert_eq!(parked(&p, a).await, None, "destroyed: not kept");
        // A session that won't go and is forgotten hands what it was keeping on.
        left_hidden(&p, a, (40, 3), 100).await;
        let _stuck = p.claim(a).await;
        p.apply_park_news(a, ParkNews::Gone { suit: (40, 3) }).await;
        let next = p.claim(a).await;
        assert_eq!(p.release(a, next.session), [ParkNews::Gone { suit: (40, 3) }]);
    }

    #[test]
    fn a_suit_put_back_but_gone_before_it_was_bound_is_not_bound() {
        let p = pilots();
        let a = id(13);
        let fate = Fate::Destroyed { by: "Viktor".into() };
        // The sector reports it gone before the server has bound its pilot to it.
        assert_eq!(p.sleeper_gone((40, 2), fate.clone()), None);
        assert_eq!(p.bind_restored((40, 2), a), Err(fate));
        assert_eq!(p.suit_owner((40, 2)), None);
        // Another, still there.
        assert_eq!(p.bind_restored((41, 2), a), Ok(()));
        assert_eq!(p.sleeper_gone((41, 2), Fate::Lost), Some(a));
        assert_eq!(p.bind_restored((41, 2), a), Ok(()), "a fate it had is told once");
    }

    #[tokio::test]
    async fn records_round_trip_through_the_store() {
        let p = pilots();
        let a = id(4);
        let mut r = p.load_or_new(&a).await;
        assert_eq!(r.address, format!("0x{}", "04".repeat(20)));
        r.credits = 1_200;
        r.sleeper = Some(Sleeper { run: p.run, suit: 12, generation: 3, since_unix: 5 });
        p.save(r.clone()).await;
        assert_eq!(p.load_or_new(&a).await, r);
        // Plain serde data: what Redis or Mongo would keep.
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<PilotRecord>(&json).unwrap(), r);
    }
}
