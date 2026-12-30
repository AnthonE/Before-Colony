//! Living in the colony over real WebTransport (survival; `docs/LIFE.md`): the pilot's body is on
//! their record and runs on the wall clock, a quarter as fast while they're away. The kitchen feeds
//! them in the bay from its credits, never more than they can eat; and sleep never starves anyone.
//! How fed they are reaches the suit they fly: a starving pilot bears a G less, and a meal puts it
//! right.

use std::path::{Path, PathBuf};
use std::time::Duration;

use bc_auth::LocalWallet;
use bc_bot::{BotClient, BotConfig};
use bc_econ::body::{ARRIVAL_FOOD_S, FULL_S};
use bc_econ::food::{Dish, HOUR};
use bc_econ::wire::Request;
use bc_proto::buttons::{FLIGHT_ASSIST, GRIP};
use bc_proto::{Faction, FrameId, InputCmd};
use bc_server::{Config, Mode, Ruleset};
use bc_sim::content::body::{Fed, STARVING_G};
use bc_sim::tuning::own_tuning;

fn config(data_dir: Option<PathBuf>) -> anyhow::Result<Config> {
    Ok(Config {
        mode: Mode::Game,
        rules: Ruleset::Survival,
        wt_port: 0,
        http_addr: "127.0.0.1:0".parse()?,
        drones: 0,
        max_clients: 8,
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

fn data_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bc-life-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The signed-in pilot's record in `dir`, as JSON, and where it is.
fn record(dir: &Path) -> anyhow::Result<(PathBuf, serde_json::Value)> {
    let file = std::fs::read_dir(dir.join("pilots"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "json"))
        .expect("the pilot's record");
    let rec = serde_json::from_slice(&std::fs::read(&file)?)?;
    Ok((file, rec))
}

/// Edits the record's body in `dir` between two server runs (the server holds it while the pilot
/// is in).
fn edit_body(dir: &Path, edit: impl FnOnce(&mut serde_json::Value)) -> anyhow::Result<()> {
    let (file, mut rec) = record(dir)?;
    edit(&mut rec["body"]);
    std::fs::write(&file, serde_json::to_vec(&rec)?)?;
    Ok(())
}

fn credits(b: &BotClient) -> u64 {
    b.core.hangar.view.as_ref().map_or(0, |v| v.credits)
}

/// Asks, and waits for the note that answers: its text, and whether it was done.
async fn ask(b: &mut BotClient, req: Request) -> anyhow::Result<(String, bool)> {
    let n = b.core.hangar.notes.len();
    b.request(&req).await?;
    b.wait_until(5.0, "an answer", |c| c.hangar.notes.len() > n).await?;
    Ok(b.core.hangar.notes[n].clone())
}

async fn refused(b: &mut BotClient, req: Request, why: &str) -> anyhow::Result<()> {
    let (text, ok) = ask(b, req.clone()).await?;
    anyhow::ensure!(!ok && text.contains(why), "{req:?}: {ok} {text}");
    Ok(())
}

async fn done(b: &mut BotClient, req: Request) -> anyhow::Result<String> {
    let (text, ok) = ask(b, req.clone()).await?;
    anyhow::ensure!(ok, "{req:?} refused: {text}");
    Ok(text)
}

/// Signs in to a server on `dir` and waits for the bay and the body.
async fn come_in(dir: &Path, w: &LocalWallet) -> anyhow::Result<(bc_server::ServerHandle, BotClient)> {
    let server = bc_server::start(config(Some(dir.to_path_buf()))?).await?;
    let http = format!("http://{}", server.http_addr);
    let mut b = BotClient::connect_as(&bot(&http, "Nell"), Some(w)).await?;
    b.wait_until(5.0, "the hangar and the body", |c| {
        c.hangar.in_hangar() && c.hangar.view.is_some() && c.hangar.body.is_some()
    })
    .await?;
    Ok((server, b))
}

/// Logs out and stops the server, so the record on disk is the last word.
async fn go(server: bc_server::ServerHandle, b: BotClient) {
    b.close().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    server.shutdown();
    tokio::time::sleep(Duration::from_millis(300)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pilot_eats_in_the_bay_and_wakes_peckish() -> anyhow::Result<()> {
    let dir = data_dir("eats");
    let w = wallet(92);
    let (server, mut b) = come_in(&dir, &w).await?;
    // An Arrival comes in fed, a meal's worth in them.
    let body = b.core.hangar.body.expect("the body");
    assert_eq!(body.fed, Fed::Fed);
    assert!(body.food_s <= ARRIVAL_FOOD_S && body.food_s + 10 >= ARRIVAL_FOOD_S, "{body:?}");

    // At the bay's terminal: a noodle bowl, paid for, fills them to the most they hold.
    let before = credits(&b);
    b.core.hangar.body = None;
    let text = done(&mut b, Request::Eat { dish: Dish::Noodles }).await?;
    assert_eq!(text, "NOODLE BOWL · 25 CR · FED");
    b.wait_until(5.0, "the bill and the body", |c| {
        c.hangar.view.as_ref().is_some_and(|v| v.credits + 25 == before) && c.hangar.body.is_some()
    })
    .await?;
    assert_eq!(b.core.hangar.body.map(|v| v.food_s), Some(FULL_S));
    // Not another bite, and nothing charged for it.
    refused(&mut b, Request::Eat { dish: Dish::FishSupper }, "another bite").await?;
    b.run_for(Duration::from_millis(500), &mut |_| bc_proto::InputCmd::default()).await?;
    assert_eq!(credits(&b), before - 25);
    assert_eq!(server.status()["game"]["hot_path_allocations"], 0);
    go(server, b).await;

    // On the record, asleep. Thirty hours away burn seven and a half of the eight in them.
    let (_, rec) = record(&dir)?;
    assert_eq!(rec["body"]["awake"], false, "{}", rec["body"]);
    edit_body(&dir, |body| {
        let at = body["at"].as_u64().expect("the body's clock");
        body["at"] = serde_json::json!(at - 30 * u64::from(HOUR));
    })?;
    let (server, b) = come_in(&dir, &w).await?;
    let body = b.core.hangar.body.expect("the body");
    assert_eq!(body.fed, Fed::Peckish, "{body:?}");
    let left = FULL_S - 30 * HOUR / 4;
    assert!(body.food_s <= left && body.food_s + 10 >= left, "{body:?}");
    assert_eq!(server.status()["game"]["hot_path_allocations"], 0);
    go(server, b).await;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sleep_never_starves_anyone() -> anyhow::Result<()> {
    let dir = data_dir("sleep");
    let w = wallet(93);
    let (server, b) = come_in(&dir, &w).await?;
    go(server, b).await;
    // Ten minutes of food left, and a week away.
    edit_body(&dir, |body| {
        let at = body["at"].as_u64().expect("the body's clock");
        body["food_s"] = serde_json::json!(600);
        body["at"] = serde_json::json!(at - 7 * 24 * u64::from(HOUR));
    })?;
    let (server, b) = come_in(&dir, &w).await?;
    let body = b.core.hangar.body.expect("the body");
    assert_eq!((body.fed, body.food_s), (Fed::Hungry, 0), "hungry, never starving: {body:?}");
    go(server, b).await;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Boards the suit in the bay and holds on in its cradle (the grip held), out in the sector: how fed
/// the pilot flies, and the G they bear.
async fn board(b: &mut BotClient) -> anyhow::Result<(Fed, f32)> {
    b.request(&Request::Launch).await?;
    for _ in 0..300 {
        b.step(&mut |_| InputCmd { buttons: GRIP | FLIGHT_ASSIST, ..InputCmd::default() }).await?;
        let own = b.world().own.filter(|o| o.alive);
        if let Some(own) = own.filter(|_| b.place() == Some(bc_econ::wire::Place::Space)) {
            return Ok((Fed::from_index(own.fed).expect("a condition"), own_tuning(&own).g_tolerance));
        }
    }
    anyhow::bail!("never launched: {:?}", b.core.hangar.notes.last())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hungry_pilot_flies_short_of_g_and_a_meal_puts_it_right() -> anyhow::Result<()> {
    let dir = data_dir("flies");
    let w = wallet(94);
    let (server, b) = come_in(&dir, &w).await?;
    go(server, b).await;
    // Nothing in them, and three hours awake on an empty stomach.
    edit_body(&dir, |body| {
        body["food_s"] = serde_json::json!(0);
        body["empty_s"] = serde_json::json!(3 * HOUR);
    })?;
    let (server, mut b) = come_in(&dir, &w).await?;
    assert_eq!(b.core.hangar.fed(), Some(Fed::Starving));

    // In the cockpit in the bay's cradle: the sector has the pilot starving. Back in from it.
    let (how, starving) = board(&mut b).await?;
    assert_eq!(how, Fed::Starving);
    b.dock().await?;

    // A fish supper at the bay's terminal.
    let text = done(&mut b, Request::Eat { dish: Dish::FishSupper }).await?;
    assert_eq!(text, "CANAL FISH SUPPER · 40 CR · FED");
    b.wait_until(5.0, "fed", |c| c.hangar.fed() == Some(Fed::Fed)).await?;

    // Out again: fed, and the G back.
    let (how, fed) = board(&mut b).await?;
    assert_eq!(how, Fed::Fed);
    assert!((fed + STARVING_G - starving).abs() < 1e-5, "starving {starving} g, fed {fed} g");
    assert_eq!(server.status()["game"]["hot_path_allocations"], 0);
    go(server, b).await;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Out in space, from the bay: the condition reaches the sector with the launch, and when it moves
/// in flight, the suit and the page both hear of it (an Arrival's default would be fed).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pilot_going_hungry_in_flight_bears_less_g_at_once() -> anyhow::Result<()> {
    use bc_sim::content::body::HUNGRY_G;
    let dir = data_dir("hungry-in-flight");
    let w = wallet(95);
    let (server, b) = come_in(&dir, &w).await?;
    go(server, b).await;
    // A few seconds of food left in them: peckish at the launch, hungry soon after.
    edit_body(&dir, |body| {
        body["food_s"] = serde_json::json!(12);
        body["well_fed_s"] = serde_json::json!(0);
    })?;
    let (server, mut b) = come_in(&dir, &w).await?;
    assert_eq!(b.core.hangar.fed(), Some(Fed::Peckish));
    b.launch().await?;
    b.wait_until(5.0, "peckish in the cockpit", |c| c.world.own.is_some_and(|o| o.fed == Fed::Peckish as u8))
        .await?;
    let peckish = own_tuning(&b.world().own.expect("own suit")).g_tolerance;
    b.wait_until(30.0, "hungry in the cockpit", |c| {
        c.world.own.is_some_and(|o| o.fed == Fed::Hungry as u8) && c.hangar.fed() == Some(Fed::Hungry)
    })
    .await?;
    let hungry = own_tuning(&b.world().own.expect("own suit")).g_tolerance;
    assert!((peckish + HUNGRY_G - hungry).abs() < 1e-5, "peckish {peckish} g, hungry {hungry} g");
    assert_eq!(server.status()["game"]["hot_path_allocations"], 0);
    go(server, b).await;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
