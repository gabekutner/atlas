mod convert;
mod device;
mod devices;
mod key;
mod messages;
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

use crate::devices::{Devices, IDLE_AFTER};
use crate::key::Key;
use crate::token::Keys;
use crate::tracking::Tracking;
use crate::watching::{HEARTBEAT_EVERY, Watching};

const TILES_IDLE: Duration = Duration::from_secs(30);
const SHORTEST_SECRET: usize = 32;

#[tokio::main]
async fn main() -> ExitCode {
	let arguments: Vec<String> = std::env::args().skip(1).collect();
	let tiles = match &arguments[..] {
		[] => setting("ATLAS_TILES", ""),
		[tiles] => tiles.clone(),
		_ => String::new(),
	};

	if tiles.is_empty() {
		eprintln!("usage: atlas-server <tiles folder or s3://bucket>, or set ATLAS_TILES");
		return ExitCode::from(2);
	}

	match serve(&tiles).await {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("{error}");
			ExitCode::FAILURE
		}
	}
}

async fn serve(tiles: &str) -> Result<(), Box<dyn Error>> {
	let key = secret("ATLAS_KEY", "check the key requests bring")?;
	let secret = secret("ATLAS_WATCH_SECRET", "check the tokens clients bring")?;

	let tiles = Arc::new(opened(tiles)?);
	let _ = rustls::crypto::ring::default_provider().install_default();
	let client = redis::Client::open(redis_address(&setting("ATLAS_REDIS", "localhost:6379")))?;
	let cache = client.get_connection_info().addr().to_string();
	let redis = client
		.get_multiplexed_async_connection()
		.await
		.map_err(|error| format!("reaching redis at {cache}: {error}"))?;

	let listener = TcpListener::bind(setting("ATLAS_ADDRESS", "0.0.0.0:8080")).await?;

	let tracking = Tracking::new(Devices::new(tiles, redis, IDLE_AFTER), Key::new(&key));
	let keys = Keys::new(secret.as_bytes())?;
	let watching = Watching::start(&client, keys, HEARTBEAT_EVERY).await?;
	let router = tracking.router().merge(watching.clone().router());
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

fn secret(name: &str, purpose: &str) -> Result<String, String> {
	let value = std::env::var(name).unwrap_or_default();

	if value.is_empty() {
		return Err(format!("{name} is needed to {purpose}"));
	}

	if value.len() < SHORTEST_SECRET {
		return Err(format!("{name} needs at least {SHORTEST_SECRET} characters"));
	}

	Ok(value)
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
