use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use atlas_match::clean::Report;
use atlas_match::geometry::moved;
use atlas_match::testmap::{ELM_START, elm};
use jsonwebtoken::{EncodingKey, Header, encode};
use redis::aio::MultiplexedConnection;
use serde::Serialize;

use crate::convert::{report_of, timestamp};
use crate::devices::Devices;
use crate::tracking::now;

pub struct Redis {
	server: Child,
	pub client: redis::Client,
}

#[derive(Serialize)]
struct Claims<'a> {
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

	encode(&Header::default(), &Claims { devices, exp }, &EncodingKey::from_secret(secret).unwrap())
		.unwrap()
}
