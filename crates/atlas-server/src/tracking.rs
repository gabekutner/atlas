use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::extract::rejection::{BytesRejection, PathRejection};
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::middleware::{Next, from_fn_with_state};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};

use crate::convert::report_of;
use crate::devices::Devices;
use crate::messages::{Batch, Location, Message};
use crate::projects::{Project, Projects};
use crate::refusal::Refusal;

type Id = Result<Path<String>, PathRejection>;

const LONGEST_ID: usize = 128;
const LOCATION_LIMIT: usize = 4 << 10;
const BATCH_LIMIT: usize = 64 << 10;

pub struct Tracking {
	devices: Devices,
	projects: Arc<Projects>,
}

impl Tracking {
	pub fn new(devices: Devices, projects: Arc<Projects>) -> Tracking {
		Tracking { devices, projects }
	}

	pub fn router(self) -> Router {
		let tracking = Arc::new(self);
		let batch = DefaultBodyLimit::max(BATCH_LIMIT);

		Router::new()
			.route("/devices/{id}/locations", post(report))
			.route("/devices/{id}/locations/batch", post(report_many).layer(batch))
			.route("/devices/{id}", get(locate).delete(forget))
			.layer(DefaultBodyLimit::max(LOCATION_LIMIT))
			.layer(from_fn_with_state(Arc::clone(&tracking), keyed))
			.with_state(tracking)
	}
}

async fn keyed(
	State(tracking): State<Arc<Tracking>>,
	mut request: Request,
	next: Next,
) -> Result<Response, Refusal> {
	let Some(key) = bearer(request.headers()) else {
		return Err(Refusal::unauthorized("missing_api_key", "The request has no API key."));
	};

	let Some(project) = tracking.projects.keyed(key).await? else {
		return Err(Refusal::unauthorized("invalid_api_key", "The API key isn't valid."));
	};

	request.extensions_mut().insert(project);

	Ok(next.run(request).await)
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
	let (scheme, key) = headers.get(AUTHORIZATION)?.to_str().ok()?.split_once(' ')?;

	scheme.eq_ignore_ascii_case("bearer").then_some(key.trim())
}

async fn report(
	State(tracking): State<Arc<Tracking>>,
	Extension(project): Extension<Arc<Project>>,
	id: Id,
	body: Result<Bytes, BytesRejection>,
) -> Result<Json<Message>, Refusal> {
	let id = device_of(id)?;
	let location: Location = serde_json::from_slice(&body?).map_err(unreadable)?;

	let Some(report) = report_of(&location, now()) else {
		return Err(Refusal::invalid("invalid_time", "at needs to be an RFC 3339 time."));
	};

	Ok(Json(tracking.devices.report(&project.id, &id, &report).await?))
}

async fn report_many(
	State(tracking): State<Arc<Tracking>>,
	Extension(project): Extension<Arc<Project>>,
	id: Id,
	body: Result<Bytes, BytesRejection>,
) -> Result<Json<Message>, Refusal> {
	let id = device_of(id)?;
	let batch: Batch = serde_json::from_slice(&body?).map_err(unreadable)?;
	let received = now();
	let mut reports = Vec::new();

	for location in &batch.locations {
		let Some(report) = report_of(location, received) else {
			return Err(Refusal::invalid("invalid_time", "at needs to be an RFC 3339 time."));
		};

		reports.push(report);
	}

	if reports.is_empty() {
		return Err(Refusal::invalid("invalid_body", "A batch needs at least one location."));
	}

	Ok(Json(tracking.devices.report_many(&project.id, &id, reports).await?))
}

async fn locate(
	State(tracking): State<Arc<Tracking>>,
	Extension(project): Extension<Arc<Project>>,
	id: Id,
) -> Result<Json<Message>, Refusal> {
	Ok(Json(tracking.devices.locate(&project.id, &device_of(id)?).await?))
}

async fn forget(
	State(tracking): State<Arc<Tracking>>,
	Extension(project): Extension<Arc<Project>>,
	id: Id,
) -> Result<Json<Message>, Refusal> {
	Ok(Json(tracking.devices.forget(&project.id, &device_of(id)?).await?))
}

fn device_of(id: Id) -> Result<String, Refusal> {
	let Path(id) = id?;

	if id.is_empty() || id.len() > LONGEST_ID {
		let message = format!("A device ID needs to be between 1 and {LONGEST_ID} bytes.");

		return Err(Refusal::invalid("invalid_device_id", message));
	}

	Ok(id)
}

fn unreadable(error: serde_json::Error) -> Refusal {
	Refusal::invalid("invalid_body", format!("The location can't be read: {error}."))
}

pub fn now() -> f64 {
	SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64())
}

#[cfg(test)]
mod tests {
	use std::time::Duration;

	use axum::body::{Body, to_bytes};
	use axum::http::StatusCode;
	use tower::ServiceExt;

	use super::*;
	use crate::devices::IDLE_AFTER;
	use crate::messages::{Matched, Tracked};
	use crate::refusal::guarded;
	use crate::testing::{KEY, PROJECT, Redis, SECRET, location, projects};

	async fn router(redis: &Redis, idle: Duration) -> Router {
		guarded(Tracking::new(redis.devices(idle).await, projects()).router())
	}

	async fn call(
		router: &Router,
		method: &str,
		path: &str,
		body: String,
	) -> (StatusCode, Message) {
		call_as(router, KEY, method, path, body).await
	}

	async fn call_as(
		router: &Router,
		key: &str,
		method: &str,
		path: &str,
		body: String,
	) -> (StatusCode, Message) {
		let request = Request::builder()
			.method(method)
			.uri(path)
			.header("authorization", format!("Bearer {key}"))
			.body(Body::from(body))
			.unwrap();

		sent(router, request).await
	}

	async fn sent(router: &Router, request: Request) -> (StatusCode, Message) {
		let response = router.clone().oneshot(request).await.unwrap();
		let (status, body) = (response.status(), to_bytes(response.into_body(), 1 << 20).await);

		(status, serde_json::from_slice(&body.unwrap()).unwrap())
	}

	async fn report(router: &Router, id: &str, meters: f64, seconds: f64) -> Message {
		let path = format!("/devices/{id}/locations");

		call(router, "POST", &path, location(meters, seconds)).await.1
	}

	async fn drive(router: &Router, id: &str) -> (Option<Tracked>, Option<Matched>) {
		let (mut now, mut matched) = (None, None);

		for i in 0..15 {
			if let Some(tracked) =
				report(router, id, 10.0 * i as f64, i as f64 - 15.0).await.tracked
			{
				matched = tracked.matched.clone().or(matched);
				now = Some(tracked);
			}
		}

		(now, matched)
	}

	async fn forget(router: &Router, id: &str) -> Message {
		call(router, "DELETE", &format!("/devices/{id}"), String::new()).await.1
	}

	async fn locate(router: &Router, id: &str) -> (StatusCode, Message) {
		call(router, "GET", &format!("/devices/{id}"), String::new()).await
	}

	#[tokio::test]
	async fn a_drive_along_elm_comes_back_matched_to_it() {
		let Some(redis) = Redis::start() else { return };
		let (_, matched) = drive(&router(&redis, IDLE_AFTER).await, "car").await;
		let matched = matched.expect("a match");

		assert_eq!(matched.road.name, "Elm Street");
		assert!(matched.path.len() >= 2);
	}

	#[tokio::test]
	async fn a_location_out_of_order_is_rejected_with_its_reason() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		report(&router, "car", 20.0, -5.0).await;

		let rejected = report(&router, "car", 10.0, -6.0).await;

		assert_eq!((rejected.kind.as_str(), rejected.device.as_str()), ("rejected", "car"));
		assert_eq!(rejected.reason, "out_of_order");
	}

	#[tokio::test]
	async fn devices_are_tracked_apart_and_can_be_forgotten() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		report(&router, "car", 20.0, -5.0).await;
		report(&router, "bike", 20.0, -5.0).await;

		assert_eq!(report(&router, "bike", 10.0, -6.0).await.kind, "rejected");
		assert_eq!(forget(&router, "bike").await.kind, "forgotten");
		assert_eq!(
			report(&router, "bike", 10.0, -6.0).await.kind,
			"update",
			"want a forgotten device to start afresh"
		);
	}

	#[tokio::test]
	async fn a_request_without_the_key_is_unauthorized() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;

		for (key, code) in [(None, "missing_api_key"), (Some("Bearer wrong"), "invalid_api_key")] {
			let mut request = Request::builder().uri("/devices/car");

			if let Some(key) = key {
				request = request.header("authorization", key);
			}

			let (status, refused) = sent(&router, request.body(Body::empty()).unwrap()).await;

			assert_eq!((status, refused.code.as_str()), (StatusCode::UNAUTHORIZED, code));
		}
	}

	#[tokio::test]
	async fn the_key_is_read_whatever_the_case_of_bearer() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		let request =
			Request::builder().uri("/devices/car").header("authorization", format!("bearer {KEY}"));

		let (status, refused) = sent(&router, request.body(Body::empty()).unwrap()).await;

		assert_eq!((status, refused.code.as_str()), (StatusCode::NOT_FOUND, "device_not_found"));
	}

	#[tokio::test]
	async fn every_refusal_comes_back_as_an_error_with_a_code() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		let large = format!(r#"{{"latitude":37.76,"padding":"{}"}}"#, "a".repeat(LOCATION_LIMIT));
		let calls = [
			("GET", "/nowhere", String::new(), StatusCode::NOT_FOUND, "not_found"),
			(
				"PUT",
				"/devices/car",
				String::new(),
				StatusCode::METHOD_NOT_ALLOWED,
				"method_not_allowed",
			),
			(
				"POST",
				"/devices/car/locations",
				large,
				StatusCode::PAYLOAD_TOO_LARGE,
				"body_too_large",
			),
			("GET", "/devices/%FF", String::new(), StatusCode::BAD_REQUEST, "invalid_device_id"),
		];

		for (method, path, body, status, code) in calls {
			let refused = call(&router, method, path, body).await;

			assert_eq!((refused.0, refused.1.kind.as_str()), (status, "error"), "{method} {path}");
			assert_eq!(refused.1.code, code, "{method} {path}");
		}
	}

	#[tokio::test]
	async fn two_projects_never_see_each_others_devices() {
		let Some(redis) = Redis::start() else { return };
		let ours = router(&redis, IDLE_AFTER).await;
		let other = Arc::new(Projects::fixed("prj_other", "other-key", SECRET));
		let theirs = Tracking::new(redis.devices(IDLE_AFTER).await, other).router();
		report(&ours, "car", 20.0, -5.0).await;

		let located = call_as(&theirs, "other-key", "GET", "/devices/car", String::new()).await;
		let forgotten =
			call_as(&theirs, "other-key", "DELETE", "/devices/car", String::new()).await;

		assert_eq!((located.0, forgotten.1.kind.as_str()), (StatusCode::NOT_FOUND, "forgotten"));
		assert_eq!(locate(&ours, "car").await.0, StatusCode::OK);
		assert_eq!(redis.usage(PROJECT).await, 1);
	}

	#[tokio::test]
	async fn a_location_that_cant_be_read_is_invalid() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		let bodies = [
			(r#"{"latitude":37.76}"#, "invalid_body"),
			(
				r#"{"at":"yesterday","latitude":37.76,"longitude":-122.49,"accuracy":5}"#,
				"invalid_time",
			),
		];

		for (body, code) in bodies {
			let (status, refused) =
				call(&router, "POST", "/devices/car/locations", body.to_string()).await;

			assert_eq!((status, refused.code.as_str()), (StatusCode::BAD_REQUEST, code), "{body}");
		}
	}

	#[tokio::test]
	async fn a_device_id_that_is_too_long_is_invalid() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		let (longest, longer) = ("a".repeat(LONGEST_ID), "a".repeat(LONGEST_ID + 1));

		assert_eq!(report(&router, &longest, 20.0, -5.0).await.kind, "update");
		assert_eq!(locate(&router, &longer).await.0, StatusCode::BAD_REQUEST);
	}

	#[tokio::test]
	async fn two_copies_of_the_server_carry_on_the_same_drive() {
		let Some(redis) = Redis::start() else { return };
		let copies = [router(&redis, IDLE_AFTER).await, router(&redis, IDLE_AFTER).await];
		let (mut matched, mut jumps) = (0, 0);

		for i in 0..15 {
			let message = report(&copies[i % 2], "car", 10.0 * i as f64, i as f64 - 15.0).await;

			if let Some(Tracked { matched: Some(m), .. }) = message.tracked {
				(matched, jumps) = (matched + 1, jumps + m.jump as usize);
			}
		}

		assert!(matched >= 5 && jumps == 1, "{matched} matched, {jumps} of them jumps");
	}

	#[tokio::test]
	async fn a_device_quiet_for_long_enough_is_forgotten() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, Duration::from_millis(300)).await;
		report(&router, "car", 20.0, -5.0).await;

		tokio::time::sleep(Duration::from_millis(400)).await;

		assert_eq!(
			report(&router, "car", 10.0, -6.0).await.kind,
			"update",
			"want the device to have started afresh"
		);
	}

	#[tokio::test]
	async fn locating_a_device_gives_its_latest_position() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		let (now, matched) = drive(&router, "car").await;
		let located = locate(&router, "car").await.1.tracked.unwrap();

		assert!(matched.is_some());
		assert_eq!((located.now, located.matched), (now.unwrap().now, matched));
	}

	#[tokio::test]
	async fn locating_an_unknown_or_forgotten_device_is_not_found() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		report(&router, "car", 20.0, -5.0).await;
		forget(&router, "car").await;

		assert_eq!(locate(&router, "car").await.0, StatusCode::NOT_FOUND);
		assert_eq!(locate(&router, "bike").await.0, StatusCode::NOT_FOUND);
	}

	#[tokio::test]
	async fn a_batch_of_locations_comes_back_as_the_last_update() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		let locations: Vec<String> =
			(0..40).map(|i| location(10.0 * i as f64, i as f64 - 40.0)).collect();
		let body = format!(r#"{{"locations":[{}]}}"#, locations.join(","));

		let (status, update) = call(&router, "POST", "/devices/car/locations/batch", body).await;
		let matched = update.tracked.and_then(|tracked| tracked.matched).expect("a match");

		assert_eq!((status, update.kind.as_str()), (StatusCode::OK, "update"));
		assert_eq!(matched.road.name, "Elm Street");
		assert_eq!(locate(&router, "car").await.1.kind, "update");
	}

	#[tokio::test]
	async fn a_batch_with_nothing_usable_is_rejected_or_invalid() {
		let Some(redis) = Redis::start() else { return };
		let router = router(&redis, IDLE_AFTER).await;
		let path = "/devices/car/locations/batch";
		report(&router, "car", 20.0, -5.0).await;
		let older =
			format!(r#"{{"locations":[{},{}]}}"#, location(0.0, -9.0), location(10.0, -8.0));

		let rejected = call(&router, "POST", path, older).await.1;
		let empty = call(&router, "POST", path, r#"{"locations":[]}"#.to_string()).await;

		assert_eq!(
			(rejected.kind.as_str(), rejected.reason.as_str()),
			("rejected", "out_of_order")
		);
		assert_eq!((empty.0, empty.1.code.as_str()), (StatusCode::BAD_REQUEST, "invalid_body"));
	}
}
