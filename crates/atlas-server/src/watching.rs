use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{State, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;
use futures_util::StreamExt;
use redis::aio::{MultiplexedConnection, PubSubSink};
use redis::{AsyncCommands, RedisResult};
use tokio::sync::{Mutex, Notify, mpsc, watch};

use crate::devices::{LATEST, UPDATES};
use crate::token::Keys;
use crate::watcher;

pub const HEARTBEAT_EVERY: Duration = Duration::from_secs(10);
pub const GOING_AWAY: u16 = 1001;
pub const UNAUTHORIZED: u16 = 4001;
pub const BEHIND: u16 = 4002;
pub const FULL: u16 = 1013;

const READ_LIMIT: usize = 64 << 10;

#[derive(Clone)]
pub struct Watching {
	shared: Arc<Shared>,
}

struct Shared {
	redis: MultiplexedConnection,
	keys: Keys,
	heartbeat: Duration,
	limit: usize,
	hub: Mutex<Hub>,
	gone: Notify,
}

struct Hub {
	sink: PubSubSink,
	closed: bool,
	next: u64,
	viewers: HashMap<u64, Viewer>,
	watchers: HashMap<String, HashSet<u64>>,
}

#[derive(Clone)]
pub struct Viewer {
	queue: mpsc::Sender<String>,
	stop: watch::Sender<Option<Close>>,
}

#[derive(Clone, Debug)]
pub struct Close {
	pub code: u16,
	pub reason: String,
}

impl Watching {
	pub async fn start(
		client: &redis::Client,
		keys: Keys,
		heartbeat: Duration,
		limit: usize,
	) -> RedisResult<Watching> {
		let redis = client.get_multiplexed_async_connection().await?;
		let (sink, stream) = client.get_async_pubsub().await?.split();
		let hub =
			Hub { sink, closed: false, next: 0, viewers: HashMap::new(), watchers: HashMap::new() };
		let (hub, gone) = (Mutex::new(hub), Notify::new());
		let watching =
			Watching { shared: Arc::new(Shared { redis, keys, heartbeat, limit, hub, gone }) };

		tokio::spawn(watching.clone().dispatch(stream));

		Ok(watching)
	}

	pub fn router(self) -> Router {
		Router::new().route("/subscribe", get(upgrade)).with_state(self)
	}

	pub fn keys(&self) -> &Keys {
		&self.shared.keys
	}

	pub fn heartbeat(&self) -> Duration {
		self.shared.heartbeat
	}

	pub async fn arrive(&self, viewer: Viewer) -> Result<u64, Close> {
		let mut hub = self.shared.hub.lock().await;

		if hub.closed {
			return Err(Close { code: GOING_AWAY, reason: "the server is restarting".to_string() });
		}

		if hub.viewers.len() >= self.shared.limit {
			return Err(Close { code: FULL, reason: "the server is full".to_string() });
		}

		let id = hub.next;
		hub.next += 1;
		hub.viewers.insert(id, viewer);

		Ok(id)
	}

	pub async fn depart(&self, id: u64) {
		let mut hub = self.shared.hub.lock().await;
		hub.viewers.remove(&id);

		self.shared.gone.notify_waiters();
	}

	pub async fn join(&self, id: u64, device: &str) -> RedisResult<()> {
		let mut hub = self.shared.hub.lock().await;

		if hub.closed {
			return Err((redis::ErrorKind::Io, "the server is closing").into());
		}

		if !hub.watchers.contains_key(device) {
			hub.sink.subscribe(format!("{UPDATES}{device}")).await?;
		}

		hub.watchers.entry(device.to_string()).or_default().insert(id);

		let latest: Option<String> =
			self.shared.redis.clone().get(format!("{LATEST}{device}")).await?;
		if let (Some(latest), Some(viewer)) = (latest, hub.viewers.get(&id)) {
			viewer.send(latest);
		}

		Ok(())
	}

	pub async fn leave(&self, id: u64, device: &str) -> RedisResult<()> {
		let mut hub = self.shared.hub.lock().await;

		let Some(watchers) = hub.watchers.get_mut(device) else {
			return Ok(());
		};

		watchers.remove(&id);
		if !watchers.is_empty() {
			return Ok(());
		}

		hub.watchers.remove(device);
		hub.sink.unsubscribe(format!("{UPDATES}{device}")).await
	}

	pub async fn close(&self) {
		let mut hub = self.shared.hub.lock().await;
		hub.closed = true;
		hub.viewers.values().for_each(|viewer| viewer.stop(GOING_AWAY, "the server is restarting"));
		drop(hub);

		loop {
			let gone = self.shared.gone.notified();
			tokio::pin!(gone);
			gone.as_mut().enable();

			if self.shared.hub.lock().await.viewers.is_empty() {
				return;
			}

			gone.await;
		}
	}

	async fn dispatch(self, mut stream: redis::aio::PubSubStream) {
		while let Some(message) = stream.next().await {
			let (channel, Ok(data)) = (message.get_channel_name(), message.get_payload::<String>())
			else {
				continue;
			};

			let device = channel.strip_prefix(UPDATES).unwrap_or(channel);
			let hub = self.shared.hub.lock().await;

			for id in hub.watchers.get(device).into_iter().flatten() {
				if let Some(viewer) = hub.viewers.get(id) {
					viewer.send(data.clone());
				}
			}
		}
	}
}

impl Viewer {
	pub fn new(queue: mpsc::Sender<String>, stop: watch::Sender<Option<Close>>) -> Viewer {
		Viewer { queue, stop }
	}

	pub fn send(&self, data: String) {
		if self.queue.try_send(data).is_err() {
			self.stop(BEHIND, "fell too far behind on updates");
		}
	}

	pub fn stop(&self, code: u16, reason: &str) {
		let close = Close { code, reason: reason.to_string() };

		self.stop.send_if_modified(|stopped| stopped.is_none() && stopped.replace(close).is_none());
	}
}

async fn upgrade(State(watching): State<Watching>, socket: WebSocketUpgrade) -> Response {
	socket.max_message_size(READ_LIMIT).on_upgrade(|socket| watcher::watch(socket, watching))
}
