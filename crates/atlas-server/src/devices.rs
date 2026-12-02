use std::io;
use std::sync::Arc;
use std::time::Duration;

use atlas_match::clean::{Reason, Report};
use atlas_match::tracking::Update;
use atlas_reader::Tiles;
use redis::aio::MultiplexedConnection;
use redis::{AsyncCommands, RedisError, Script};

use crate::convert::{rejected, tracked, tracked_of};
use crate::device::Device;
use crate::messages::Message;
use crate::proto::{LocateResponse, Matched, ReportResponse};

pub const UPDATES: &str = "atlas:updates:";
pub const LATEST: &str = "atlas:latest:";
pub const IDLE_AFTER: Duration = Duration::from_secs(10 * 60);

const DEVICE: &str = "atlas:device:";
const MATCHED: &str = "atlas:matched:";
const SAVE_ATTEMPTS: usize = 5;

const SAVE: &str = r"
local stored = redis.call('GET', KEYS[1]) or ''
if stored ~= ARGV[1] then
	return 0
end

redis.call('SET', KEYS[1], ARGV[2], 'PX', ARGV[5])

if ARGV[3] ~= '' then
	redis.call('SET', KEYS[2], ARGV[3], 'PX', ARGV[5])
	redis.call('PUBLISH', KEYS[4], ARGV[3])
end

if ARGV[4] ~= '' then
	redis.call('SET', KEYS[3], ARGV[4], 'PX', ARGV[5])
end

return 1
";

pub struct Devices {
	tiles: Arc<Tiles>,
	redis: MultiplexedConnection,
	idle: Duration,
	save: Script,
}

#[derive(Debug)]
pub enum Failure {
	Busy,
	Unknown,
	Redis(RedisError),
	Map(io::Error),
	Stored(serde_json::Error),
}

struct Saving {
	data: Vec<u8>,
	update: String,
	matched: String,
}

impl Devices {
	pub fn new(tiles: Arc<Tiles>, redis: MultiplexedConnection, idle: Duration) -> Devices {
		Devices { tiles, redis, idle, save: Script::new(SAVE) }
	}

	pub async fn report(&self, id: &str, report: &Report) -> Result<ReportResponse, Failure> {
		for _ in 0..SAVE_ATTEMPTS {
			let stored: Option<Vec<u8>> = self.redis.clone().get(format!("{DEVICE}{id}")).await?;
			let (tiles, given) = (Arc::clone(&self.tiles), (stored.clone(), report.clone()));
			let matching = tokio::task::spawn_blocking(move || matched(tiles, given.0, &given.1));
			let (data, outcome) = matching.await.map_err(io::Error::other)??;
			let mut saving = Saving { data, update: String::new(), matched: String::new() };

			let response = match outcome {
				Err(reason) => rejected(reason),
				Ok(update) => {
					let now = tracked_of(&update);
					let matched = now.matched.as_ref().map(serde_json::to_string).transpose()?;
					saving.matched = matched.unwrap_or_default();
					saving.update = Message::update(id, now.clone()).encoded();

					tracked(now)
				}
			};

			if self.saved(id, stored.unwrap_or_default(), saving).await? {
				return Ok(response);
			}
		}

		Err(Failure::Busy)
	}

	pub async fn forget(&self, id: &str) -> Result<(), Failure> {
		let keys = [DEVICE, LATEST, MATCHED].map(|prefix| format!("{prefix}{id}"));
		let forgotten = Message::forgotten(id).encoded();

		let mut forgetting = redis::pipe();
		forgetting
			.atomic()
			.del(&keys)
			.ignore()
			.publish(format!("{UPDATES}{id}"), forgotten)
			.ignore();
		forgetting.query_async::<()>(&mut self.redis.clone()).await?;

		Ok(())
	}

	pub async fn locate(&self, id: &str) -> Result<LocateResponse, Failure> {
		let keys = [format!("{LATEST}{id}"), format!("{MATCHED}{id}")];
		let (latest, matched): (Option<String>, Option<String>) =
			self.redis.clone().mget(&keys).await?;

		let Some(latest) = latest else {
			return Err(Failure::Unknown);
		};

		let tracked = serde_json::from_str::<Message>(&latest)?.tracked.unwrap_or_default();
		let matched =
			matched.map(|matched| serde_json::from_str::<Matched>(&matched)).transpose()?;

		Ok(LocateResponse { now: tracked.now, matched, off_road: tracked.off_road })
	}

	async fn saved(&self, id: &str, stored: Vec<u8>, saving: Saving) -> Result<bool, RedisError> {
		let keys = [DEVICE, LATEST, MATCHED, UPDATES].map(|prefix| format!("{prefix}{id}"));
		let mut invocation = self.save.key(&keys);
		invocation.arg(stored).arg(saving.data).arg(saving.update).arg(saving.matched);

		let done: i64 = invocation
			.arg(self.idle.as_millis() as u64)
			.invoke_async(&mut self.redis.clone())
			.await?;

		Ok(done == 1)
	}
}

type Matching = (Vec<u8>, Result<Update, Reason>);

fn matched(tiles: Arc<Tiles>, stored: Option<Vec<u8>>, report: &Report) -> io::Result<Matching> {
	let mut device = match &stored {
		Some(data) => Device::load(tiles, data)?,
		None => Device::new(tiles),
	};

	let outcome = device.report(report)?;

	Ok((device.save(), outcome))
}

impl From<RedisError> for Failure {
	fn from(error: RedisError) -> Failure {
		Failure::Redis(error)
	}
}

impl From<io::Error> for Failure {
	fn from(error: io::Error) -> Failure {
		Failure::Map(error)
	}
}

impl From<serde_json::Error> for Failure {
	fn from(error: serde_json::Error) -> Failure {
		Failure::Stored(error)
	}
}
