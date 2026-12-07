use std::collections::HashSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::ws::{CloseFrame, Message as Frame, WebSocket};
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, interval, sleep, timeout};

use crate::convert::timestamp;
use crate::devices::scoped;
use crate::messages::Message;
use crate::token::{Grant, Keys, issuer};
use crate::watching::{Close, FAILED, UNAUTHORIZED, Viewer, Watching};

const QUEUE_SIZE: usize = 64;
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
const AUTHORIZE_WITHIN: Duration = Duration::from_secs(10);
const LONGEST_TOKEN: Duration = Duration::from_secs(60 * 60);
const CLOCK_DRIFT: Duration = Duration::from_secs(60);
const NORMAL: u16 = 1000;

struct Watcher {
	id: u64,
	watching: Watching,
	viewer: Viewer,
	project: Option<String>,
	allowed: Option<HashSet<String>>,
	devices: HashSet<String>,
	expires: Instant,
}

pub async fn watch(socket: WebSocket, watching: Watching) {
	let ((queue, mut queued), (stop, mut stopped)) =
		(mpsc::channel(QUEUE_SIZE), watch::channel(None));
	let viewer = Viewer::new(queue, stop);
	let (mut out, mut incoming) = socket.split();

	let id = match watching.arrive(viewer.clone()).await {
		Ok(id) => id,
		Err(close) => return closed(&mut out, close).await,
	};

	let expires = Instant::now() + AUTHORIZE_WITHIN;
	let mut w = Watcher {
		id,
		watching,
		viewer,
		project: None,
		allowed: None,
		devices: HashSet::new(),
		expires,
	};
	let mut heartbeat = interval(w.watching.heartbeat());
	heartbeat.tick().await;

	loop {
		tokio::select! {
			frame = incoming.next() => match frame {
				Some(Ok(Frame::Text(text))) => w.handle(text.as_bytes()).await,
				Some(Ok(Frame::Binary(data))) => w.handle(&data).await,
				Some(Ok(Frame::Ping(_) | Frame::Pong(_))) => {}
				_ => w.viewer.stop(NORMAL, ""),
			},
			Some(data) = queued.recv() => w.put(&mut out, data).await,
			_ = heartbeat.tick() => w.put(&mut out, Message::named("heartbeat").encoded()).await,
			_ = sleep_until(w.expires) => w.viewer.stop(UNAUTHORIZED, w.overdue()),
			_ = stopped.changed() => break,
		}
	}

	let close = stopped.borrow().clone().unwrap_or(Close { code: NORMAL, reason: String::new() });
	closed(&mut out, close).await;

	for device in w.devices.clone() {
		w.leave(&device).await;
	}

	w.watching.depart(w.id).await;
}

impl Watcher {
	async fn handle(&mut self, data: &[u8]) {
		let Ok(message) = serde_json::from_slice::<Message>(data) else {
			return self.refuse("invalid_message", "The message isn't valid JSON.", Vec::new());
		};

		match message.kind.as_str() {
			"authorize" => self.authorize(&message.token).await,
			"subscribe" => self.subscribe(message.devices).await,
			"unsubscribe" => self.unsubscribe(message.devices).await,
			_ => self.refuse("unknown_message_type", "The message's type isn't known.", Vec::new()),
		}
	}

	fn refuse(&self, code: &str, message: &str, devices: Vec<String>) {
		self.viewer.send(Message::failure(code, message, devices).encoded());
	}

	fn disallowed(&self, devices: Vec<String>) {
		self.refuse("devices_not_allowed", "The token doesn't allow these devices.", devices);
	}

	fn overdue(&self) -> &'static str {
		match self.allowed {
			Some(_) => "the token expired",
			None => "no authorize message arrived in time",
		}
	}

	async fn authorize(&mut self, token: &str) {
		let grant = match self.granted(token).await {
			Ok(grant) => grant,
			Err(close) => return self.viewer.stop(close.code, &close.reason),
		};

		let left = Duration::from_secs(grant.exp).saturating_sub(since_epoch());

		if left > LONGEST_TOKEN + CLOCK_DRIFT {
			return self.viewer.stop(UNAUTHORIZED, "the token lasts longer than an hour");
		}

		let allowed: HashSet<String> = grant.devices.into_iter().collect();
		self.expires = Instant::now() + left;
		self.viewer.send(Message::authorized(timestamp(grant.exp as f64)).encoded());

		let dropped: Vec<String> =
			self.devices.iter().filter(|device| !allowed.contains(*device)).cloned().collect();
		self.allowed = Some(allowed);

		if !dropped.is_empty() {
			self.unsubscribe(dropped.clone()).await;
			self.disallowed(dropped);
		}
	}

	async fn granted(&mut self, token: &str) -> Result<Grant, Close> {
		let Some(issuer) = issuer(token) else {
			return Err(unauthorized("the token isn't valid"));
		};

		if self.project.as_ref().is_some_and(|project| *project != issuer) {
			return Err(unauthorized("the token is for another project"));
		}

		let project = match self.watching.projects().named(&issuer).await {
			Ok(Some(project)) => project,
			Ok(None) => return Err(unauthorized("the token isn't valid")),
			Err(error) => return Err(failed("the token couldn't be checked", error)),
		};

		let keys = Keys::new(project.secret.as_bytes())
			.map_err(|error| failed("the token couldn't be checked", error))?;
		let grant = keys.check(token).map_err(unauthorized)?;
		self.project = Some(issuer);

		Ok(grant)
	}

	async fn leave(&self, device: &str) {
		if let Some(project) = &self.project {
			let _ = self.watching.leave(self.id, &scoped(project, device)).await;
		}
	}

	async fn subscribe(&mut self, devices: Vec<String>) {
		let (Some(allowed), Some(project)) = (&self.allowed, &self.project) else {
			return self.viewer.stop(UNAUTHORIZED, "authorize first");
		};

		let (wanted, refused): (Vec<String>, Vec<String>) =
			devices.into_iter().partition(|device| allowed.contains(device));

		for device in wanted {
			if self.devices.contains(&device) {
				continue;
			}

			if let Err(error) = self.watching.join(self.id, &scoped(project, &device)).await {
				let close = failed("couldn't watch the device", error);

				return self.viewer.stop(close.code, &close.reason);
			}

			self.devices.insert(device);
		}

		if !refused.is_empty() {
			self.disallowed(refused);
		}
	}

	async fn unsubscribe(&mut self, devices: Vec<String>) {
		for device in devices {
			if self.devices.remove(&device) {
				self.leave(&device).await;
			}
		}
	}

	async fn put(&self, out: &mut SplitSink<WebSocket, Frame>, data: String) {
		if !matches!(timeout(WRITE_TIMEOUT, out.send(Frame::Text(data.into()))).await, Ok(Ok(()))) {
			self.viewer.stop(NORMAL, "");
		}
	}
}

async fn closed(out: &mut SplitSink<WebSocket, Frame>, close: Close) {
	let frame = CloseFrame { code: close.code, reason: close.reason.into() };
	let _ = timeout(WRITE_TIMEOUT, out.send(Frame::Close(Some(frame)))).await;
}

fn unauthorized(reason: &str) -> Close {
	Close { code: UNAUTHORIZED, reason: reason.to_string() }
}

fn failed(reason: &str, error: impl std::fmt::Display) -> Close {
	eprintln!("{reason}: {error}");

	Close { code: FAILED, reason: reason.to_string() }
}

async fn sleep_until(at: Instant) {
	sleep(at.saturating_duration_since(Instant::now())).await;
}

fn since_epoch() -> Duration {
	SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

#[cfg(test)]
mod tests {
	use std::net::SocketAddr;
	use std::sync::Arc;

	use futures_util::{SinkExt, StreamExt};
	use tokio::net::{TcpListener, TcpStream};
	use tokio_tungstenite::tungstenite::Message as Sent;
	use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

	use super::*;
	use crate::devices::{Devices, IDLE_AFTER};
	use crate::projects::Projects;
	use crate::testing::{PROJECT, Redis, SECRET, along, projects, token};
	use crate::watching::{BEHIND, GOING_AWAY};

	struct Viewer(WebSocketStream<MaybeTlsStream<TcpStream>>);

	async fn watched(redis: &Redis, heartbeat: Duration) -> (SocketAddr, Watching) {
		let watching = Watching::start(&redis.client, projects(), heartbeat).await.unwrap();
		let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
		let address = listener.local_addr().unwrap();

		tokio::spawn(axum::serve(listener, watching.clone().router()).into_future());

		(address, watching)
	}

	async fn report(devices: &Devices, id: &str, meters: f64, seconds: f64) {
		devices.report(PROJECT, id, &along(meters, seconds)).await.unwrap();
	}

	impl Viewer {
		async fn connect(address: SocketAddr) -> Viewer {
			Viewer(connect_async(format!("ws://{address}/subscribe")).await.unwrap().0)
		}

		async fn send(&mut self, message: Message) {
			self.0.send(Sent::text(message.encoded())).await.unwrap();
		}

		async fn read(&mut self) -> Option<Result<Message, u16>> {
			let frame =
				timeout(Duration::from_secs(5), self.0.next()).await.expect("nothing came")?;

			match frame.unwrap() {
				Sent::Text(text) => Some(Ok(serde_json::from_str(&text).unwrap())),
				Sent::Close(frame) => Some(Err(frame.map_or(0, |frame| frame.code.into()))),
				_ => None,
			}
		}

		async fn next(&mut self) -> Message {
			loop {
				match self.read().await {
					Some(Ok(message)) if message.kind != "heartbeat" => return message,
					Some(Err(code)) => panic!("closed with {code}"),
					_ => {}
				}
			}
		}

		async fn closed_with(&mut self) -> u16 {
			loop {
				match self.read().await {
					Some(Err(code)) => return code,
					None => return 0,
					Some(Ok(_)) => {}
				}
			}
		}

		async fn authorize(&mut self, devices: &[&str], seconds: i64) -> Message {
			self.send(Message {
				token: token(SECRET.as_bytes(), devices, seconds),
				..Message::named("authorize")
			})
			.await;
			self.next().await
		}

		async fn subscribe(&mut self, devices: &[&str]) {
			let devices = devices.iter().map(|device| device.to_string()).collect();
			self.send(Message { devices, ..Message::named("subscribe") }).await;
		}

		async fn watching(&mut self, devices: &[&str]) {
			assert_eq!(self.authorize(devices, 3600).await.kind, "authorized");
			self.subscribe(devices).await;
		}
	}

	#[tokio::test]
	async fn a_viewer_gets_updates_for_a_device_reported_to_another_copy() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;

		viewer.watching(&["car"]).await;
		tokio::time::sleep(Duration::from_millis(100)).await;
		report(&redis.devices(IDLE_AFTER).await, "car", 0.0, -5.0).await;

		let update = viewer.next().await;
		assert!(
			update.kind == "update"
				&& update.device == "car"
				&& !update.tracked.unwrap().now.at.is_empty()
		);
	}

	#[tokio::test]
	async fn a_client_never_hears_another_projects_device_of_the_same_name() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;
		let devices = redis.devices(IDLE_AFTER).await;

		viewer.watching(&["car"]).await;
		tokio::time::sleep(Duration::from_millis(100)).await;
		devices.report("prj_other", "car", &along(500.0, -6.0)).await.unwrap();
		report(&devices, "car", 0.0, -5.0).await;

		let update = viewer.next().await.tracked.unwrap();
		assert_eq!(update.now.point.latitude, along(0.0, -5.0).point.latitude);
	}

	#[tokio::test]
	async fn a_token_from_an_unknown_project_or_signed_with_another_secret_is_refused() {
		let Some(redis) = Redis::start() else { return };
		let other = Arc::new(Projects::fixed("prj_other", "other-key", "other-secret"));
		let watching =
			Watching::start(&redis.client, other, Duration::from_secs(60)).await.unwrap();
		let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
		let unknown = listener.local_addr().unwrap();
		tokio::spawn(axum::serve(listener, watching.router()).into_future());

		let mut viewer = Viewer::connect(unknown).await;
		viewer
			.send(Message {
				token: token(SECRET.as_bytes(), &["car"], 60),
				..Message::named("authorize")
			})
			.await;
		assert_eq!(viewer.closed_with().await, UNAUTHORIZED);

		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;
		viewer
			.send(Message {
				token: token(b"wrong-secret", &["car"], 60),
				..Message::named("authorize")
			})
			.await;
		assert_eq!(viewer.closed_with().await, UNAUTHORIZED);
	}

	#[tokio::test]
	async fn a_viewer_arriving_late_gets_the_latest_update_first() {
		let Some(redis) = Redis::start() else { return };
		let devices = redis.devices(IDLE_AFTER).await;
		report(&devices, "car", 0.0, -6.0).await;
		report(&devices, "car", 10.0, -5.0).await;

		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;
		viewer.watching(&["car"]).await;

		let update = viewer.next().await;
		assert!(update.kind == "update" && update.device == "car", "{update:?}");
	}

	#[tokio::test]
	async fn a_viewer_only_gets_the_devices_its_token_allows() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;

		viewer.watching(&["car"]).await;
		viewer.subscribe(&["bike"]).await;

		let refused = viewer.next().await;
		assert!(refused.kind == "error" && refused.devices == ["bike"], "{refused:?}");

		let devices = redis.devices(IDLE_AFTER).await;
		report(&devices, "bike", 0.0, -6.0).await;
		report(&devices, "car", 0.0, -5.0).await;

		assert_eq!(viewer.next().await.device, "car");
	}

	#[tokio::test]
	async fn a_bad_token_or_subscribing_first_closes_the_connection_as_unauthorized() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let (mut bad, mut early) = (Viewer::connect(address).await, Viewer::connect(address).await);

		bad.send(Message { token: "not a token".to_string(), ..Message::named("authorize") }).await;
		early.subscribe(&["car"]).await;

		assert_eq!(bad.closed_with().await, UNAUTHORIZED);
		assert_eq!(early.closed_with().await, UNAUTHORIZED);
	}

	#[tokio::test]
	async fn a_message_that_cant_be_read_gets_an_error_and_the_connection_stays() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;

		viewer.0.send(Sent::text("not json")).await.unwrap();
		let unreadable = viewer.next().await;
		viewer.send(Message::named("dance")).await;
		let unknown = viewer.next().await;

		assert_eq!(
			(unreadable.kind.as_str(), unreadable.code.as_str()),
			("error", "invalid_message")
		);
		assert_eq!(unknown.code, "unknown_message_type");
		assert_eq!(viewer.authorize(&["car"], 3600).await.kind, "authorized");
	}

	#[tokio::test]
	async fn a_plain_request_to_subscribe_is_refused_as_an_error() {
		use tokio::io::{AsyncReadExt, AsyncWriteExt};

		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut stream = TcpStream::connect(address).await.unwrap();
		let mut answer = String::new();

		stream
			.write_all(b"GET /subscribe HTTP/1.1\r\nhost: atlas\r\nconnection: close\r\n\r\n")
			.await
			.unwrap();
		stream.read_to_string(&mut answer).await.unwrap();

		assert!(answer.starts_with("HTTP/1.1 426"), "{answer}");
		assert!(answer.contains(r#""code":"upgrade_required""#), "{answer}");
	}

	#[tokio::test]
	async fn a_token_that_lasts_too_long_closes_the_connection_as_unauthorized() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;
		let token = token(SECRET.as_bytes(), &["car"], 2 * 60 * 60);

		viewer.send(Message { token, ..Message::named("authorize") }).await;

		assert_eq!(viewer.closed_with().await, UNAUTHORIZED);
	}

	#[tokio::test]
	async fn the_health_check_answers_ok() {
		use tokio::io::{AsyncReadExt, AsyncWriteExt};

		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
		let request = "GET /health HTTP/1.1\r\nhost: atlas\r\nconnection: close\r\n\r\n";
		let mut answer = String::new();

		stream.write_all(request.as_bytes()).await.unwrap();
		stream.read_to_string(&mut answer).await.unwrap();

		assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("ok"), "{answer}");
	}

	#[tokio::test]
	async fn a_token_running_out_closes_the_connection() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;

		viewer.authorize(&["car"], 2).await;

		assert_eq!(viewer.closed_with().await, UNAUTHORIZED);
	}

	#[tokio::test]
	async fn a_renewed_token_keeps_the_connection() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;

		viewer.authorize(&["car"], 2).await;
		viewer.authorize(&["car"], 3600).await;
		viewer.subscribe(&["car"]).await;

		tokio::time::sleep(Duration::from_millis(2500)).await;
		report(&redis.devices(IDLE_AFTER).await, "car", 0.0, -5.0).await;

		assert_eq!(viewer.next().await.kind, "update");
	}

	#[tokio::test]
	async fn a_viewer_hears_heartbeats_while_nothing_happens() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_millis(50)).await;

		let heard = Viewer::connect(address).await.read().await;
		assert!(
			matches!(heard, Some(Ok(Message { ref kind, .. })) if kind == "heartbeat"),
			"{heard:?}"
		);
	}

	#[tokio::test]
	async fn unsubscribing_stops_the_updates() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;

		viewer.watching(&["car", "bike"]).await;
		viewer
			.send(Message { devices: vec!["car".to_string()], ..Message::named("unsubscribe") })
			.await;
		tokio::time::sleep(Duration::from_millis(100)).await;

		let devices = redis.devices(IDLE_AFTER).await;
		report(&devices, "car", 0.0, -6.0).await;
		report(&devices, "bike", 0.0, -5.0).await;

		assert_eq!(viewer.next().await.device, "bike");
	}

	#[tokio::test]
	async fn forgetting_a_device_tells_its_viewers() {
		let Some(redis) = Redis::start() else { return };
		let (address, _watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;

		viewer.watching(&["car"]).await;
		tokio::time::sleep(Duration::from_millis(100)).await;
		redis.devices(IDLE_AFTER).await.forget(PROJECT, "car").await.unwrap();

		let forgotten = viewer.next().await;
		assert!(forgotten.kind == "forgotten" && forgotten.device == "car", "{forgotten:?}");
	}

	#[tokio::test]
	async fn closing_the_server_sends_viewers_elsewhere() {
		let Some(redis) = Redis::start() else { return };
		let (address, watching) = watched(&redis, Duration::from_secs(60)).await;
		let mut viewer = Viewer::connect(address).await;
		viewer.watching(&["car"]).await;

		let closing = tokio::spawn(async move { watching.close().await });

		assert_eq!(viewer.closed_with().await, GOING_AWAY);
		closing.await.unwrap();
	}

	#[tokio::test]
	async fn a_viewer_that_falls_behind_is_let_go() {
		let (queue, mut queued) = mpsc::channel(1);
		let (stop, stopped) = watch::channel(None);
		let viewer = crate::watching::Viewer::new(queue, stop);

		viewer.send("first".to_string());
		viewer.send("second".to_string());

		assert_eq!(queued.recv().await.as_deref(), Some("first"));
		assert_eq!(stopped.borrow().as_ref().map(|close| close.code), Some(BEHIND));
	}
}
