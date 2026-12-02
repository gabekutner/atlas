mod convert;
mod device;
mod devices;
mod key;
mod messages;
#[allow(clippy::all)]
mod proto;
mod token;
mod tracking;
mod watcher;
mod watching;

#[cfg(test)]
mod testing;

use std::error::Error;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use atlas_bucket::{Bucket, Keys, SCHEME};
use atlas_reader::Tiles;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tonic::service::interceptor::InterceptedService;

use crate::devices::{Devices, IDLE_AFTER};
use crate::key::Key;
use crate::proto::tracking_server::TrackingServer;
use crate::token::Keys as Tokens;
use crate::tracking::Tracking;
use crate::watching::{HEARTBEAT_EVERY, Watching};

const TILES_IDLE: Duration = Duration::from_secs(30);
const SHORTEST_SECRET: usize = 32;
const REPORT_LIMIT: usize = 4 << 10;

#[tokio::main]
async fn main() -> ExitCode {
	let arguments: Vec<String> = std::env::args().collect();

	let [_, tiles] = &arguments[..] else {
		eprintln!("usage: atlas-server <tiles folder or s3://bucket>");
		return ExitCode::from(2);
	};

	match serve(tiles).await {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("{error}");
			ExitCode::FAILURE
		}
	}
}

async fn serve(tiles: &str) -> Result<(), Box<dyn Error>> {
	let key = secret("ATLAS_KEY", "check the key callers bring")?;
	let secret = secret("ATLAS_WATCH_SECRET", "check the tokens viewers bring")?;

	let tiles = Arc::new(opened(tiles)?);
	let _ = rustls::crypto::ring::default_provider().install_default();
	let client = redis::Client::open(redis_address(&setting("ATLAS_REDIS", "localhost:6379")))?;
	let cache = client.get_connection_info().addr().to_string();
	let redis = client
		.get_multiplexed_async_connection()
		.await
		.map_err(|error| format!("reaching redis at {cache}: {error}"))?;

	let api_address: SocketAddr = setting("ATLAS_ADDRESS", "0.0.0.0:50051").parse()?;
	let watch_on = TcpListener::bind(setting("ATLAS_WATCH_ADDRESS", "0.0.0.0:8080")).await?;

	let tracking = TrackingServer::new(Tracking::new(Devices::new(tiles, redis, IDLE_AFTER)));
	let tracking = tracking.max_decoding_message_size(REPORT_LIMIT);
	let tracking = InterceptedService::new(tracking, Key::new(&key));
	let keys = Tokens::new(secret.as_bytes())?;
	let watching = Watching::start(&client, keys, HEARTBEAT_EVERY).await?;
	let (stopping, stop) = watch::channel(());

	println!("gRPC on {api_address}, watching on {}", watch_on.local_addr()?);

	let api = tonic::transport::Server::builder()
		.add_service(tracking)
		.serve_with_shutdown(api_address, stopped(stop.clone()));
	let viewers = axum::serve(watch_on, watching.clone().router())
		.with_graceful_shutdown(stopped(stop.clone()));
	let closing = async {
		stopped(stop).await;
		watching.close().await;
	};

	tokio::spawn(async move {
		stop_signal().await;
		let _ = stopping.send(());
	});

	let (api, viewers, ()) = tokio::join!(api, viewers, closing);
	api?;
	viewers?;

	Ok(())
}

fn opened(tiles: &str) -> Result<Tiles, Box<dyn Error>> {
	if !tiles.starts_with(SCHEME) {
		return Ok(Tiles::open(Path::new(tiles), TILES_IDLE)?);
	}

	let endpoint = required("ATLAS_BUCKET_ENDPOINT", "reach the bucket")?;
	let (id, secret) = (
		required("ATLAS_BUCKET_KEY", "read the bucket")?,
		required("ATLAS_BUCKET_SECRET", "read the bucket")?,
	);
	let keys = Keys { id, secret, region: setting("ATLAS_BUCKET_REGION", "auto") };
	let megabytes: u64 = setting("ATLAS_CACHE_LIMIT", "1024").parse()?;
	let cache = std::env::var("ATLAS_CACHE").ok().filter(|cache| !cache.is_empty());
	let cache = cache.map_or_else(|| std::env::temp_dir().join("atlas"), PathBuf::from);

	std::fs::create_dir_all(&cache)?;
	let bucket = Bucket::open(&endpoint, tiles, keys)?;

	Ok(Tiles::fetched(Box::new(bucket), &cache, megabytes << 20, TILES_IDLE)?)
}

fn redis_address(given: &str) -> String {
	if given.contains("://") { given.to_string() } else { format!("redis://{given}") }
}

fn required(name: &str, purpose: &str) -> Result<String, String> {
	let value = std::env::var(name).unwrap_or_default();

	if value.is_empty() {
		return Err(format!("{name} is needed to {purpose}"));
	}

	Ok(value)
}

fn secret(name: &str, purpose: &str) -> Result<String, String> {
	let value = required(name, purpose)?;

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
