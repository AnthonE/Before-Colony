//! The retired cylinder's homes, paid back over real WebTransport: a pilot who held one when the
//! city was taken down comes in and is paid back in full, once, whatever restarts come between;
//! and the register as it was is kept beside the settled one.

use std::path::PathBuf;
use std::time::Duration;

use bc_auth::LocalWallet;
use bc_bot::{BotClient, BotConfig};
use bc_proto::{Faction, FrameId};
use bc_server::{Config, Mode, Ruleset};

fn config(data_dir: PathBuf) -> anyhow::Result<Config> {
    Ok(Config {
        mode: Mode::Game,
        rules: Ruleset::Survival,
        wt_port: 0,
        http_addr: "127.0.0.1:0".parse()?,
        drones: 0,
        max_clients: 8,
        data_dir: Some(data_dir),
        ..Config::default()
    })
}

/// Signs `w` in to a server on `dir`, and out again: the credits in their hangar once it's in, and
/// what the server said.
async fn visit(dir: &std::path::Path, w: &LocalWallet) -> anyhow::Result<(u64, Vec<String>)> {
    let server = bc_server::start(config(dir.to_path_buf())?).await?;
    let cfg = BotConfig {
        server: format!("http://{}", server.http_addr),
        name: "Ada".into(),
        frame: FrameId::Argo,
        faction: Faction::Colonies,
    };
    let mut b = BotClient::connect_as(&cfg, Some(w)).await?;
    b.wait_until(5.0, "the hangar", |c| c.hangar.in_hangar() && c.hangar.view.is_some()).await?;
    b.run_for(Duration::from_millis(1_500), &mut |_| Default::default()).await?;
    let credits = b.core.hangar.view.as_ref().map_or(0, |v| v.credits);
    let said = b.core.hangar.notes.iter().map(|(t, _)| t.clone()).collect();
    b.close().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    server.shutdown();
    tokio::time::sleep(Duration::from_millis(300)).await;
    Ok((credits, said))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_home_in_the_old_city_is_paid_back_once() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("bc-homes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let mut secret = [0u8; 32];
    secret[31] = 96;
    let w = LocalWallet::from_secret(&secret).expect("a valid key");
    // Before there was a home: what an Arrival has.
    let (before, _) = visit(&dir, &w).await?;

    // The register the last build with homes saved: a house of theirs, bought.
    let who = String::from_utf8(bc_auth::lower_hex(&w.address()).to_vec())?;
    let saved = format!(
        r#"{{"held":{{"77":{{"holder":"{who}","name":"Ada","tenure":{{"Deed":{{"paid":96000,"seen":1790000000}}}},
        "lock":{{"code":null,"guest_code":null,"locked":true,"crew":["{who}"],"guests":[],"misses":0,"last_miss":0,"shut_until":0}},
        "open":true,"since":1789000000}}}},"accounts":{{}},
        "rent_taken":0,"sold_for":96000,"paid_back":0,"furniture_sold":0,"furniture_back":0}}"#
    );
    std::fs::write(dir.join("homes.json"), &saved)?;
    let (after, said) = visit(&dir, &w).await?;
    assert_eq!(after - before, 96_000, "{said:?}");
    assert!(said.iter().any(|t| t.contains("96,000 CR")), "{said:?}");
    // The register as it was, kept.
    assert_eq!(std::fs::read_to_string(dir.join("homes.before-refund.json"))?, saved);

    // And never twice.
    let (again, _) = visit(&dir, &w).await?;
    assert_eq!(again, after);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
