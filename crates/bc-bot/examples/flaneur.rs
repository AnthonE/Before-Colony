//! An agent on foot in the ring's town (survival rules): it rides a spoke's lift down to Hub Gate's
//! square and strolls out across it and back, so a pilot waking there finds someone about. It walks
//! with the browser's own legs (`bc_bot::Stroll`), so the server takes every step.
//!
//!   cargo run -p bc-bot --release --example flaneur -- --server http://127.0.0.1:8080 --name Flaneur-01

use std::time::{Duration, Instant};

use bc_bot::{BotClient, BotConfig, Stroll};
use bc_proto::{Faction, FrameId, InputCmd};
use clap::Parser;

#[derive(Parser)]
struct Args {
    #[arg(long, default_value = "http://127.0.0.1:8080")]
    server: String,
    #[arg(long, default_value = "Flaneur-01")]
    name: String,
    /// How far out across the square it strolls, m.
    #[arg(long, default_value_t = 24.0)]
    reach: f32,
    /// How far round the ring from the lift's step it walks, m (agents started together each take
    /// their own line).
    #[arg(long, default_value_t = 4.0)]
    aside: f32,
    /// Seconds to stay (0 = until interrupted).
    #[arg(long, default_value_t = 0)]
    secs: u64,
    /// The agent's wallet: a key file, made on first use and readable by its owner only
    /// (`bc_bot::key`). Without one the agent plays as a guest.
    #[arg(long)]
    key: Option<std::path::PathBuf>,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("info"))
        .with_target(false)
        .init();
    let a = Args::parse();
    let cfg = BotConfig {
        server: a.server,
        name: a.name.clone(),
        frame: FrameId::Argo,
        faction: Faction::Colonies,
    };
    let wallet = a.key.as_deref().map(bc_bot::key::load_or_create).transpose()?;
    let mut bot = loop {
        match BotClient::connect_as(&cfg, wallet.as_ref()).await {
            Ok(b) => break b,
            Err(e) => {
                tracing::warn!("connect failed: {e:#}; retrying");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    };
    anyhow::ensure!(bot.survival(), "the town is survival's");
    bot.go_down_to_the_town().await?;
    tracing::info!(name = %a.name, "down in the town, strolling");
    let mut stroll = Stroll::new(0, a.reach, a.aside);
    let started = Instant::now();
    let (mut last, mut last_report) = (started, started);
    while a.secs == 0 || started.elapsed() < Duration::from_secs(a.secs) {
        let dt = last.elapsed().as_secs_f32().min(0.25);
        last = Instant::now();
        let pose = stroll.step(dt);
        bot.set_pose(pose);
        bot.step(&mut |_| InputCmd::default()).await?;
        if last_report.elapsed() > Duration::from_secs(10) {
            last_report = Instant::now();
            let people: Vec<String> = bot.people().into_iter().map(|(_, n, _)| n).collect();
            tracing::info!(out = stroll.out() as i32, ?people, "strolling");
        }
    }
    bot.close().await;
    Ok(())
}
