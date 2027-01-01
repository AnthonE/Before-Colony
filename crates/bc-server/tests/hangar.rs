//! Survival rules over real WebTransport: a pilot starts on foot in their hangar with a worn Argo,
//! works the bay (fits and strips parts, trades on the exchange, queues the fabricator), launches
//! the suit, flies it back into the dock and docks, and finds it standing in the bay again. A
//! signed-in pilot's hangar is theirs: it's there when they come back, even after the server
//! restarts, when the server keeps its records in a data directory.

use std::path::PathBuf;
use std::time::Duration;

use bc_auth::LocalWallet;
use bc_bot::{BotClient, BotConfig};
use bc_client_core::Identity;
use bc_econ::Bay;
use bc_econ::exchange::Side;
use bc_econ::item::{Item, Material};
use bc_econ::suit::Slot;
use bc_econ::wire::{Outcome, Place, Request};
use bc_proto::buttons::FLIGHT_ASSIST;
use bc_proto::{Faction, FrameId, InputCmd, Part, WeaponKind};
use bc_server::{Config, Mode, Ruleset};
use bc_sim::content::systems::DAMAGED;
use bc_sim::content::{Kit, Kits, ModuleKind, System};

fn config(data_dir: Option<PathBuf>) -> anyhow::Result<Config> {
    Ok(Config {
        mode: Mode::Game,
        rules: Ruleset::Survival,
        wt_port: 0,
        http_addr: "127.0.0.1:0".parse()?,
        drones: 0,
        max_clients: 8,
        craft_speed: 20.0,
        data_dir,
        ..Config::default()
    })
}

fn bot(http: &str, name: &str) -> BotConfig {
    BotConfig { server: http.into(), name: name.into(), frame: FrameId::Argo, faction: Faction::Colonies }
}

fn wallet(k: u8) -> LocalWallet {
    let mut secret = [0u8; 32];
    secret[31] = k;
    LocalWallet::from_secret(&secret).expect("a valid key")
}

/// The suit standing in the bay, as the pilot was last told.
fn docked(b: &BotClient) -> Option<bc_econ::Suit> {
    match &b.core.hangar.view.as_ref()?.bay {
        Bay::Docked { suit } => Some(suit.clone()),
        _ => None,
    }
}

async fn ask(b: &mut BotClient, req: Request) -> anyhow::Result<String> {
    let n = b.core.hangar.notes.len();
    b.request(&req).await?;
    b.wait_until(5.0, "an answer", |c| c.hangar.notes.len() > n).await.or_else(|e| {
        // A refusal is an answer too.
        let (why, _) = b.core.hangar.notes.last().cloned().unwrap_or_default();
        if b.core.hangar.notes.len() > n { Ok(()) } else { Err(e.context(why)) }
    })?;
    let (text, ok) = b.core.hangar.notes[n].clone();
    anyhow::ensure!(ok, "{req:?} refused: {text}");
    Ok(text)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pilot_works_the_bay_launches_and_docks() -> anyhow::Result<()> {
    let server = bc_server::start(config(None)?).await?;
    let http = format!("http://{}", server.http_addr);
    let mut b = BotClient::connect(&bot(&http, "Nico")).await?;
    assert!(b.survival());
    b.wait_until(5.0, "the hangar", |c| {
        c.hangar.in_hangar() && c.hangar.view.is_some() && c.hangar.market.is_some()
    })
    .await?;
    // The starter kit: a worn Argo with no beam rifle, and 2,000 credits.
    let suit = docked(&b).expect("a suit in the bay");
    assert_eq!(suit.line, FrameId::Argo);
    assert_eq!(suit.mounts, [false, true, true]);
    assert_eq!(b.core.hangar.credits(), 2_000);
    // A new arrival is told so, and their Argo's radiators are tired.
    b.wait_until(5.0, "the arrival news", |c| !c.hangar.news.is_empty()).await?;
    assert!(b.core.hangar.news[0].contains("ARRIVAL"), "{:?}", b.core.hangar.news);
    assert_eq!(suit.faults.level(System::Radiators), DAMAGED);
    let status = server.status();
    assert_eq!(status["game"]["rules"], "survival");
    assert_eq!(status["game"]["hangars"][0]["place"], "hangar");

    // The bay: the left arm comes off with its weapons, and goes back on.
    let text = ask(&mut b, Request::Strip { slot: Slot::Part { part: Part::ArmL } }).await?;
    assert!(text.contains("OFF"), "{text}");
    assert_eq!(docked(&b).unwrap().mounts, [false, false, false]);
    ask(&mut b, Request::Fit { item: Item::Part(FrameId::Argo, Part::ArmL) }).await?;
    ask(&mut b, Request::Fit { item: Item::Weapon(WeaponKind::MachineCannon) }).await?;
    ask(&mut b, Request::Fit { item: Item::Weapon(WeaponKind::BeamSaber) }).await?;
    assert_eq!(docked(&b).unwrap().mounts, [false, true, true]);
    // The rifle an Arrival is given goes on, and there's no second one: a refusal says why.
    ask(&mut b, Request::Fit { item: Item::Weapon(WeaponKind::BeamRifle) }).await?;
    assert_eq!(docked(&b).unwrap().mounts, [true, true, true]);
    ask(&mut b, Request::Strip { slot: Slot::Mount { mount: 0 } }).await?;
    assert!(ask(&mut b, Request::Fit { item: Item::Weapon(WeaponKind::HeavyBeamRifle) }).await.is_err());

    // The exchange: steel sold to the colony pays; an order above its bid waits in the book.
    let steel = Item::Material(Material::Steel);
    ask(&mut b, Request::Order { item: steel, side: Side::Sell, price: 1, qty: 100, rest: false }).await?;
    assert!(b.core.hangar.credits() > 2_000);
    ask(&mut b, Request::Order { item: steel, side: Side::Sell, price: 90_000, qty: 50, rest: true }).await?;
    b.wait_until(5.0, "the order on the market", |c| {
        c.hangar.market.as_ref().is_some_and(|m| m.orders.iter().any(|o| o.item == steel && o.qty == 50))
    })
    .await?;
    let id = b.core.hangar.market.as_ref().unwrap().orders[0].id;
    ask(&mut b, Request::CancelOrder { id }).await?;

    // Overhauling: the colony sells machined components and electronics, and a G-seat.
    let comps = Item::Material(Material::Components);
    let elec = Item::Material(Material::Electronics);
    assert!(ask(&mut b, Request::Overhaul { part: None }).await.is_err(), "nothing to do it with");
    ask(&mut b, Request::Order { item: comps, side: Side::Buy, price: 30_000, qty: 20, rest: false }).await?;
    ask(&mut b, Request::Order { item: elec, side: Side::Buy, price: 60_000, qty: 5, rest: false }).await?;
    let text = ask(&mut b, Request::Overhaul { part: None }).await?;
    assert!(text.contains("RADIATORS"), "{text}");
    assert!(docked(&b).unwrap().faults.is_empty());
    let seat = Item::Module(ModuleKind::GSeat);
    ask(&mut b, Request::Order { item: seat, side: Side::Buy, price: 1_500, qty: 1, rest: false }).await?;
    ask(&mut b, Request::Fit { item: seat }).await?;
    assert!(docked(&b).unwrap().modules.contains(&Some(ModuleKind::GSeat)));

    // The fabricator wants volatiles for munitions, and there are none; the colony sells
    // propellant, though.
    assert!(
        ask(&mut b, Request::Craft { item: Item::Material(Material::Munitions), batches: 1 }).await.is_err()
    );
    let propellant = Item::Material(Material::Propellant);
    ask(&mut b, Request::Order { item: propellant, side: Side::Buy, price: 3_000, qty: 200, rest: false })
        .await?;

    // A stim and two chaff from the colony's chandlers: the rack takes them at launch.
    let (stim, chaff) = (Item::Kit(Kit::Stim), Item::Kit(Kit::Chaff));
    let ask_of = |item: Item| bc_econ::catalogue::value(item) * 3 / 2;
    ask(&mut b, Request::Order { item: stim, side: Side::Buy, price: ask_of(stim), qty: 1, rest: false })
        .await?;
    ask(&mut b, Request::Order { item: chaff, side: Side::Buy, price: ask_of(chaff), qty: 2, rest: false })
        .await?;

    // Launch: out of its bay's door, flying, its paint as worn as its life has made it on
    // everyone's roster (the starter is second-hand).
    assert_eq!(suit.weathering.level(), 2);
    b.launch().await?;
    assert_eq!(b.place(), Some(Place::Space));
    b.wait_until(5.0, "its weathering on the roster", |c| {
        c.world.own_slot().is_some_and(|slot| bc_client_core::weathering(&c.world, slot) == 2)
    })
    .await?;
    let own = b.world().own.expect("own suit");
    assert!(own.alive && own.frame == FrameId::Argo);
    assert_eq!(own.weapon_ready & 0b001, 0, "no beam rifle fitted");
    let g = bc_sim::tuning::own_tuning(&own).g_tolerance;
    assert!(g > 6.0, "it flies with its G-seat");
    // The rack, and the hotbar: a stim lifts the G the pilot bears.
    assert_eq!((Kits(own.kits).get(Kit::Stim), Kits(own.kits).get(Kit::Chaff)), (1, 2));
    b.use_kit(Kit::Stim).await?;
    let own = b.world().own.expect("own suit");
    assert!(own.stim > 0);
    assert!(bc_sim::tuning::own_tuning(&own).g_tolerance > g);
    assert!(b.use_kit(Kit::Stim).await.is_err(), "the rack is out of them");
    // Thrown out of its bay's door on the ring: fly home to the dock off the hub's mouth, come to
    // rest in it, and dock.
    let fa = bc_sim::content::frame(FrameId::Argo).fa_speed;
    let dock = bc_sim::content::salvage::DOCK_CENTER;
    let home = |c: &bc_client_core::InputContext| {
        let s = &c.predict.state;
        let d = dock - s.pos;
        let want = d.normalize_or_zero() * (d.length() * 0.4).min(150.0);
        let stick = s.rot.conjugate() * want / fa;
        let q = |x: f32| (x.clamp(-1.0, 1.0) * 127.0).round() as i8;
        InputCmd {
            thrust: [q(stick.x), q(stick.y), q(stick.z)],
            aim: s.rot * glam::Vec3::Z,
            buttons: FLIGHT_ASSIST,
            ..InputCmd::default()
        }
    };
    let mut flown = 0;
    while b.world().own.is_some_and(|o| o.pos.distance(dock) > 150.0 || o.vel.length() > 5.0) {
        b.step(&mut |c| home(c)).await?;
        flown += 1;
        assert!(flown < 90 * 100, "never made it home to the dock");
    }
    b.dock().await?;
    assert_eq!(b.place(), Some(Place::Hangar));
    let (outcome, _) = b.core.hangar.sorties.last().cloned().expect("a sortie");
    assert_eq!(outcome, Outcome::Docked);
    let back = docked(&b).expect("the suit is back in the bay");
    assert_eq!(back.parts, suit.parts, "nothing hit it");
    // The paint remembers the sortie.
    assert_eq!(back.weathering.sorties, suit.weathering.sorties + 1);
    assert!(back.modules.contains(&Some(ModuleKind::GSeat)), "the G-seat came home");
    assert!(back.propellant > 0 && back.propellant <= back.tank());
    // What the rack didn't use is back on the shelf.
    let held = |item: Item| {
        b.core.hangar.view.as_ref().unwrap().stock.iter().find(|(i, _)| *i == item).map_or(0, |e| e.1)
    };
    assert_eq!((held(stim), held(chaff)), (0, 2));
    // The debrief: the stim the rack used, at the colony's value, and nothing earned.
    let debrief = b.core.hangar.last_debrief.clone().expect("a debrief");
    let rack = bc_econ::catalogue::value(stim) as i64;
    assert!(debrief.lines.iter().any(|l| l.what == "THE RACK" && l.cr == -rack), "{debrief:?}");
    assert!(debrief.lines.iter().all(|l| l.cr < 0) && debrief.net() <= -rack, "{debrief:?}");
    b.close().await;
    server.shutdown();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_signed_in_pilots_hangar_outlives_the_server() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("bc-hangar-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let w = wallet(9);
    {
        let server = bc_server::start(config(Some(dir.clone()))?).await?;
        let http = format!("http://{}", server.http_addr);
        let mut b = BotClient::connect_with(
            &bot(&http, "Kai"),
            Identity::Wallet { address: w.address(), resume: None },
            Some(&w),
        )
        .await?;
        b.wait_until(5.0, "the hangar", |c| c.hangar.view.is_some()).await?;
        // The head off, and melted down.
        ask(&mut b, Request::Strip { slot: Slot::Part { part: Part::Head } }).await?;
        ask(&mut b, Request::Scrap { item: Item::Part(FrameId::Argo, Part::Head) }).await?;
        assert!(docked(&b).unwrap().parts[Part::Head as usize].is_none());
        b.close().await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        server.shutdown();
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    // Another run of the server, the same data directory.
    let server = bc_server::start(config(Some(dir.clone()))?).await?;
    let http = format!("http://{}", server.http_addr);
    let mut b = BotClient::connect_with(
        &bot(&http, "Kai"),
        Identity::Wallet { address: w.address(), resume: None },
        Some(&w),
    )
    .await?;
    b.wait_until(5.0, "the hangar", |c| c.hangar.view.is_some()).await?;
    let suit = docked(&b).expect("the suit is still in the bay");
    assert!(suit.parts[Part::Head as usize].is_none(), "still without its head");
    assert!(
        b.core.hangar.view.as_ref().unwrap().stock.iter().any(|(i, _)| *i == Item::Material(Material::Steel))
    );
    b.close().await;
    server.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_suit_left_out_there_is_woken_in_or_towed_home() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("bc-hangar-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let w = wallet(10);
    let me = Identity::Wallet { address: w.address(), resume: None };
    {
        let server = bc_server::start(config(Some(dir.clone()))?).await?;
        let http = format!("http://{}", server.http_addr);
        let mut b = BotClient::connect_with(&bot(&http, "Tomas"), me, Some(&w)).await?;
        b.wait_until(5.0, "the hangar", |c| c.hangar.view.is_some()).await?;
        b.launch().await?;
        let slot = b.world().own.unwrap().slot;
        // Gone mid-sortie: the suit sleeps out there, and the bay says it's out.
        b.drop_link();
        tokio::time::sleep(Duration::from_millis(500)).await;
        let mut b = BotClient::connect_with(&bot(&http, "Tomas"), me, Some(&w)).await?;
        assert!(b.core.welcome.unwrap().woke);
        b.wait_until(5.0, "back in the cockpit", |c| {
            c.hangar.place == Some(Place::Space) && c.world.own.is_some()
        })
        .await?;
        assert_eq!(b.world().own.unwrap().slot, slot, "the same suit");
        assert!(matches!(b.core.hangar.view.as_ref().unwrap().bay, Bay::Out { .. }));
        b.drop_link();
        tokio::time::sleep(Duration::from_millis(500)).await;
        server.shutdown();
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    // The server restarted: the sleeper is gone, and the colony's tugs brought the suit in.
    let server = bc_server::start(config(Some(dir.clone()))?).await?;
    let http = format!("http://{}", server.http_addr);
    let mut b = BotClient::connect_with(&bot(&http, "Tomas"), me, Some(&w)).await?;
    b.wait_until(5.0, "the hangar", |c| c.hangar.in_hangar() && c.hangar.view.is_some()).await?;
    assert_eq!(b.core.hangar.sorties.last().map(|s| s.0), Some(Outcome::Recovered));
    assert!(docked(&b).is_some(), "standing in the bay");
    b.close().await;
    server.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Writes the signed-in pilot's record in `dir` as one who lost their suit and everything else:
/// the bay empty, no credits, nothing in the stores.
fn ruin(dir: &std::path::Path) -> anyhow::Result<()> {
    let file = std::fs::read_dir(dir.join("pilots"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "json"))
        .expect("the pilot's record");
    let mut rec: serde_json::Value = serde_json::from_slice(&std::fs::read(&file)?)?;
    let h = &mut rec["hangar"];
    h["bay"] = serde_json::json!({ "state": "empty" });
    h["credits"] = 0.into();
    h["stores"] = serde_json::to_value(bc_econ::Stores::default())?;
    // No new pilot, advanced the first few without a wait.
    h["blooded"] = true.into();
    h["advances"] = bc_econ::hangar::FIRST_ADVANCES.into();
    std::fs::write(&file, serde_json::to_vec(&rec)?)?;
    Ok(())
}

/// A floor under loss: a signed-in pilot back after losing everything finds a worn Argo in the
/// gantry, advanced by the Charter Board, and the news says so; lost and broke again within the
/// half hour, they don't get a second.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pilot_who_lost_everything_is_advanced_a_worn_argo() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("bc-hangar-floor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let w = wallet(11);
    let me = Identity::Wallet { address: w.address(), resume: None };
    let advanced = |b: &BotClient| b.core.hangar.news.iter().any(|n| n.contains("ADVANCES YOU A WORN"));
    for visit in 0..3 {
        let server = bc_server::start(config(Some(dir.clone()))?).await?;
        let http = format!("http://{}", server.http_addr);
        let mut b = BotClient::connect_with(&bot(&http, "Nico"), me, Some(&w)).await?;
        b.wait_until(5.0, "the hangar", |c| c.hangar.in_hangar() && c.hangar.view.is_some()).await?;
        match visit {
            // Arrived: the Arrival's own Argo.
            0 => assert!(docked(&b).is_some() && !advanced(&b)),
            // Lost and broke: advanced another.
            1 => {
                let suit = docked(&b).expect("a suit in the gantry");
                assert_eq!(suit.line, FrameId::Argo);
                assert!(advanced(&b), "news: {:?}", b.core.hangar.news);
            }
            // Again, inside the half hour: nothing.
            _ => assert!(docked(&b).is_none() && !advanced(&b), "advanced twice in half an hour"),
        }
        b.close().await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        server.shutdown();
        tokio::time::sleep(Duration::from_millis(300)).await;
        ruin(&dir)?;
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Writes when the Charter Board last advanced the signed-in pilot in `dir` a suit (unix seconds).
fn advanced_at(dir: &std::path::Path, at: u64) -> anyhow::Result<()> {
    let file = std::fs::read_dir(dir.join("pilots"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "json"))
        .expect("the pilot's record");
    let mut rec: serde_json::Value = serde_json::from_slice(&std::fs::read(&file)?)?;
    rec["hangar"]["reissued_at"] = at.into();
    std::fs::write(&file, serde_json::to_vec(&rec)?)?;
    Ok(())
}

/// Broke in the bay with the half hour since the last advance not quite up, a pilot isn't left to
/// wait for their next visit: the Charter Board's advance comes the moment it's due, with the news.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_broke_pilot_is_advanced_a_argo_the_moment_the_half_hour_is_up() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("bc-hangar-due-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let w = wallet(13);
    let me = Identity::Wallet { address: w.address(), resume: None };
    let advanced =
        |c: &bc_client_core::ClientCore| c.hangar.news.iter().any(|n| n.contains("ADVANCES YOU A WORN"));
    // Arrived, and gone.
    {
        let server = bc_server::start(config(Some(dir.clone()))?).await?;
        let http = format!("http://{}", server.http_addr);
        let mut b = BotClient::connect_with(&bot(&http, "Hilde"), me, Some(&w)).await?;
        b.wait_until(5.0, "the hangar", |c| c.hangar.in_hangar() && c.hangar.view.is_some()).await?;
        b.close().await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        server.shutdown();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    // Lost everything since, and advanced a suit the last time a little under half an hour ago.
    ruin(&dir)?;
    let early = 8;
    advanced_at(&dir, bc_server::pilots::unix_now() + early - bc_econ::hangar::REISSUE_EVERY_SECS)?;
    let server = bc_server::start(config(Some(dir.clone()))?).await?;
    let http = format!("http://{}", server.http_addr);
    let mut b = BotClient::connect_with(&bot(&http, "Hilde"), me, Some(&w)).await?;
    b.wait_until(5.0, "the hangar", |c| c.hangar.in_hangar() && c.hangar.view.is_some()).await?;
    assert!(docked(&b).is_none() && !advanced(&b.core), "advanced before it was due");
    b.wait_until(early as f64 + 10.0, "the advance", advanced).await?;
    b.wait_until(5.0, "the suit in the gantry", |c| {
        matches!(c.hangar.view.as_ref().map(|v| &v.bay), Some(Bay::Docked { .. }))
    })
    .await?;
    assert_eq!(docked(&b).map(|s| s.line), Some(FrameId::Argo));
    assert_eq!(b.core.hangar.news.iter().filter(|n| n.contains("ADVANCES YOU A WORN")).count(), 1);
    b.close().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    server.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Ejecting (`docs/DESIGN.md`, "Doom and ejecting"): a pilot who gets out of their suit loses it,
/// and hears so; if they leave before the colony's tugs reach the wreck, it's towed in at once,
/// and what's on it (its whole torso included: it wasn't doomed) waits in their stores next time. A
/// new pilot isn't charged for it, nor left waiting for the tugs: another stands in their bay, armed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pilot_who_ejects_has_the_wreck_towed_home() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("bc-hangar-eject-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let w = wallet(12);
    let me = Identity::Wallet { address: w.address(), resume: None };
    let server = bc_server::start(config(Some(dir.clone()))?).await?;
    let http = format!("http://{}", server.http_addr);
    let mut b = BotClient::connect_with(&bot(&http, "Kai"), me, Some(&w)).await?;
    b.wait_until(5.0, "the hangar", |c| c.hangar.in_hangar() && c.hangar.view.is_some()).await?;
    b.launch().await?;
    assert!(!b.doomed());
    assert!(b.self_destruct().await.is_err(), "only a doomed suit blows up");
    b.eject().await?;
    b.wait_until(10.0, "the loss", |c| c.hangar.sorties.iter().any(|s| s.0 == Outcome::Lost)).await?;
    let (_, text) = b.core.hangar.sorties.last().cloned().unwrap();
    assert!(text.contains("YOU EJECTED"), "{text}");
    let debrief = b.core.hangar.last_debrief.clone().expect("a debrief");
    assert!(debrief.lines.is_empty(), "{debrief:?}");
    b.wait_until(10.0, "back in the hangar, another suit there", |c| {
        c.hangar.in_hangar() && c.hangar.armed()
    })
    .await?;
    assert!(docked(&b).is_some_and(|s| s.line == FrameId::Argo));
    // Gone before the tugs get there: the wreck comes in now.
    b.close().await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut b = BotClient::connect_with(&bot(&http, "Kai"), me, Some(&w)).await?;
    b.wait_until(5.0, "the hangar", |c| c.hangar.in_hangar() && c.hangar.view.is_some()).await?;
    let parts: Vec<(Part, u8)> =
        b.core.hangar.view.as_ref().unwrap().parts.iter().map(|u| (u.part, u.condition)).collect();
    assert!(parts.contains(&(Part::Torso, 40)), "its torso came home: {parts:?}");
    assert!(parts.contains(&(Part::Head, 40)), "{parts:?}");
    b.close().await;
    server.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
