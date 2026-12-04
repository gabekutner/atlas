use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use atlas_match::clean::Report;
use atlas_match::geometry::moved;
use atlas_match::testmap::{ELM_START, elm};
use jsonwebtoken::{EncodingKey, Header, encode};
use redis::aio::MultiplexedConnection;
use serde::Serialize;

use crate::convert::{report_of, timestamp};
use crate::devices::Devices;
use crate::projects::Projects;
use crate::tracking::now;

pub const PROJECT: &str = "prj_test";
pub const KEY: &str = "test-key";
pub const SECRET: &str = "test-secret";

pub struct Postgres {
	server: Child,
	folder: PathBuf,
	pub address: String,
}

pub struct Redis {
	server: Child,
	pub client: redis::Client,
}

#[derive(Serialize)]
struct Claims<'a> {
	iss: &'a str,
	devices: &'a [&'a str],
	exp: u64,
}

impl Redis {
	pub fn start() -> Option<Redis> {
		let port = TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok()?.port();
		let mut command = Command::new("redis-server");
		command.args(["--port", &port.to_string(), "--save", "", "--appendonly", "no"]);

		let Ok(server) = command.stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
			eprintln!("skipped: redis-server is not installed");
			return None;
		};

		let client = redis::Client::open(format!("redis://127.0.0.1:{port}")).unwrap();

		for _ in 0..200 {
			if client.get_connection().is_ok() {
				return Some(Redis { server, client });
			}

			std::thread::sleep(Duration::from_millis(10));
		}

		panic!("redis-server didn't start on port {port}");
	}

	pub async fn connection(&self) -> MultiplexedConnection {
		self.client.get_multiplexed_async_connection().await.unwrap()
	}

	pub async fn devices(&self, idle: Duration) -> Devices {
		Devices::new(elm(), self.connection().await, idle)
	}

	pub async fn usage(&self, project: &str) -> u64 {
		let keys: Vec<String> = redis::cmd("KEYS")
			.arg(format!("atlas:usage:{project}:*"))
			.query_async(&mut self.connection().await)
			.await
			.unwrap();
		let counts: Vec<u64> =
			redis::cmd("MGET").arg(&keys).query_async(&mut self.connection().await).await.unwrap();

		counts.iter().sum()
	}
}

impl Postgres {
	pub fn start() -> Option<Postgres> {
		let port = TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok()?.port();
		let folder = std::env::temp_dir().join(format!("atlas-postgres-{port}"));
		let made = Command::new("initdb")
			.args(["--auth", "trust", "--username", "atlas", "--no-sync", "--pgdata"])
			.arg(&folder)
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status();

		if !made.is_ok_and(|status| status.success()) {
			eprintln!("skipped: postgres is not installed");
			return None;
		}

		let mut command = Command::new("postgres");
		command.arg("-D").arg(&folder).arg("-k").arg(&folder).args(["-p", &port.to_string()]);
		command.args(["-c", "listen_addresses=127.0.0.1"]);

		let server = command.stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
		let address = format!("postgres://atlas@127.0.0.1:{port}/postgres");

		for _ in 0..500 {
			if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
				return Some(Postgres { server, folder, address });
			}

			std::thread::sleep(Duration::from_millis(10));
		}

		panic!("postgres didn't start on port {port}");
	}
}

impl Drop for Postgres {
	fn drop(&mut self) {
		let _ = self.server.kill();
		let _ = self.server.wait();
		let _ = std::fs::remove_dir_all(&self.folder);
	}
}

pub fn projects() -> Arc<Projects> {
	Arc::new(Projects::fixed(PROJECT, KEY, SECRET))
}

impl Drop for Redis {
	fn drop(&mut self) {
		let _ = self.server.kill();
		let _ = self.server.wait();
	}
}

pub fn location(meters: f64, seconds: f64) -> String {
	let p = moved(ELM_START, meters, meters * 111.0 / 880.0);
	let (at, latitude, longitude) = (timestamp(now() + seconds), p.latitude, p.longitude);

	format!(
		r#"{{"at":"{at}","latitude":{latitude},"longitude":{longitude},"accuracy":5,"speed":10,"heading":83,"activity":"in_vehicle"}}"#
	)
}

pub fn along(meters: f64, seconds: f64) -> Report {
	report_of(&serde_json::from_str(&location(meters, seconds)).unwrap(), now()).unwrap()
}

pub fn token(secret: &[u8], devices: &[&str], seconds: i64) -> String {
	let exp = (now() as i64 + seconds) as u64;

	encode(
		&Header::default(),
		&Claims { iss: PROJECT, devices, exp },
		&EncodingKey::from_secret(secret).unwrap(),
	)
	.unwrap()
}
