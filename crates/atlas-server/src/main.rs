mod accounts;
mod convert;
mod device;
mod devices;
mod mailer;
mod managing;
mod messages;
mod oauth;
mod projects;
mod refusal;
mod signing;
mod token;
mod tracking;
mod watcher;
mod watching;

#[cfg(test)]
mod testing;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use atlas_bucket::{Bucket, SCHEME};
use atlas_reader::Tiles;
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::accounts::Accounts;
use crate::devices::{Devices, IDLE_AFTER};
use crate::mailer::Mailer;
use crate::managing::Managing;
use crate::oauth::Provider;
use crate::projects::Projects;
use crate::signing::Signing;
use crate::tracking::Tracking;
use crate::watching::{HEARTBEAT_EVERY, Watching};

const TILES_IDLE: Duration = Duration::from_secs(30);
const CREATE_PROJECT: &str = "create-project";
const USAGE: &str = "usage: atlas-server <tiles folder or s3://bucket>, or set ATLAS_TILES
       atlas-server create-project <name>";

#[tokio::main]
async fn main() -> ExitCode {
	let arguments: Vec<String> = std::env::args().skip(1).collect();
	let done = match &arguments[..] {
		[command, name] if command == CREATE_PROJECT => create(name).await,
		[] => serve(&setting("ATLAS_TILES", "")).await,
		[tiles] => serve(tiles).await,
		_ => Err(USAGE.into()),
	};

	match done {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("{error}");
			ExitCode::FAILURE
		}
	}
}

async fn create(name: &str) -> Result<(), Box<dyn Error>> {
	let created = projects().await?.create(name, None).await.map_err(|_| "the project wasn't created")?;

	println!("ATLAS_PROJECT_ID={}", created.id);
	println!("ATLAS_API_KEY={}", created.key);
	println!("ATLAS_SECRET_KEY={}", created.secret);
	println!("The key and the secret aren't shown again.");

	Ok(())
}

async fn serve(tiles: &str) -> Result<(), Box<dyn Error>> {
	if tiles.is_empty() {
		return Err(USAGE.into());
	}

	let projects = Arc::new(projects().await?);
	let tiles = Arc::new(opened(tiles)?);
	let _ = rustls::crypto::ring::default_provider().install_default();
	let client = redis::Client::open(redis_address(&setting("ATLAS_REDIS", "localhost:6379")))?;
	let cache = client.get_connection_info().addr().to_string();
	let redis = client
		.get_multiplexed_async_connection()
		.await
		.map_err(|error| format!("reaching redis at {cache}: {error}"))?;

	let address = setting("ATLAS_ADDRESS", &format!("0.0.0.0:{}", setting("PORT", "8080")));
	let listener = TcpListener::bind(address).await?;

    let accounts = Arc::new(Accounts::new(projects.database()?.clone()).await?);
	let website = setting("ATLAS_WEBSITE_URL", "http://localhost:3000");
    let from = setting("ATLAS_EMAIL_FROM", "Atlas <onboarding@resend.dev>");
	let mailer = Mailer::new(setting("ATLAS_RESEND_KEY", ""), from);
    let managing = Managing::new(Arc::clone(&accounts), Arc::clone(&projects));
	let signing = Signing::new(accounts, providers(), mailer, website);
	let devices = Devices::new(tiles, redis, IDLE_AFTER);
	let tracking = Tracking::new(devices, Arc::clone(&projects));
	let watching = Watching::start(&client, projects, HEARTBEAT_EVERY).await?;
	let routes = tracking.router().merge(watching.clone().router()).merge(signing.router());
    let routes = routes.merge(managing.router());
	let router = refusal::guarded(routes);
	let (stopping, stop) = watch::channel(());

	println!("listening on {}", listener.local_addr()?);

	let serving = axum::serve(listener, router).with_graceful_shutdown(stopped(stop.clone()));
	let closing = async {
		stopped(stop).await;
		watching.close().await;
	};

	tokio::spawn(async move {
		stop_signal().await;
		let _ = stopping.send(());
	});

	let (serving, ()) = tokio::join!(serving, closing);
	serving?;

	Ok(())
}

async fn projects() -> Result<Projects, Box<dyn Error>> {
	let address = setting("ATLAS_DATABASE", "");

	if address.is_empty() {
		return Err("ATLAS_DATABASE is needed to know the projects".into());
	}

	Ok(Projects::connect(&address).await.map_err(|_| "the database couldn't be reached")?)
}

fn providers() -> Vec<Provider> {
	let github = (setting("ATLAS_GITHUB_ID", ""), setting("ATLAS_GITHUB_SECRET", ""));
	let google = (setting("ATLAS_GOOGLE_ID", ""), setting("ATLAS_GOOGLE_SECRET", ""));
	let mut providers = Vec::new();

	if !github.0.is_empty() {
		providers.push(Provider::github(github.0, github.1));
	}

	if !google.0.is_empty() {
		providers.push(Provider::google(google.0, google.1));
	}

	providers
}

fn opened(tiles: &str) -> Result<Tiles, Box<dyn Error>> {
	if !tiles.starts_with(SCHEME) {
		return Ok(Tiles::open(Path::new(tiles), TILES_IDLE)?);
	}

	let megabytes: u64 = setting("ATLAS_CACHE_LIMIT", "1024").parse()?;
	let cache = std::env::var("ATLAS_CACHE").ok().filter(|cache| !cache.is_empty());
	let cache = cache.map_or_else(|| std::env::temp_dir().join("atlas"), PathBuf::from);

	std::fs::create_dir_all(&cache)?;
	let bucket = Bucket::named(tiles)?;

	Ok(Tiles::fetched(Box::new(bucket), &cache, megabytes << 20, TILES_IDLE)?)
}

fn redis_address(given: &str) -> String {
	if given.contains("://") { given.to_string() } else { format!("redis://{given}") }
}

fn setting(name: &str, otherwise: &str) -> String {
	std::env::var(name)
		.ok()
		.filter(|value| !value.is_empty())
		.unwrap_or_else(|| otherwise.to_string())
}

async fn stopped(mut stop: watch::Receiver<()>) {
	let _ = stop.changed().await;
}

async fn stop_signal() {
	#[cfg(unix)]
	{
		use tokio::signal::unix::{SignalKind, signal};

		let mut terminate = signal(SignalKind::terminate()).expect("signals can be watched");
		tokio::select! {
			_ = tokio::signal::ctrl_c() => {}
			_ = terminate.recv() => {}
		}
	}

	#[cfg(not(unix))]
	let _ = tokio::signal::ctrl_c().await;
}
