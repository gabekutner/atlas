use std::time::{SystemTime, UNIX_EPOCH};

use tonic::{Request, Response, Status};

use crate::convert::report_of;
use crate::devices::{Devices, Failure};
use crate::proto::{
	ForgetRequest, ForgetResponse, LocateRequest, LocateResponse, ReportRequest, ReportResponse,
};

const LONGEST_ID: usize = 128;

pub struct Tracking {
	devices: Devices,
}

impl Tracking {
	pub fn new(devices: Devices) -> Tracking {
		Tracking { devices }
	}
}

#[tonic::async_trait]
impl crate::proto::tracking_server::Tracking for Tracking {
	async fn report(
		&self,
		request: Request<ReportRequest>,
	) -> Result<Response<ReportResponse>, Status> {
		let request = request.into_inner();
		let id = device_of(request.device_id, "a report")?;

		let Some(fix) = request.fix.filter(|fix| fix.at.is_some() && fix.point.is_some()) else {
			return Err(Status::invalid_argument("a report needs a fix with a time and a point"));
		};

		let report = report_of(&fix, now());
		self.devices.report(&id, &report).await.map(Response::new).map_err(status)
	}

	async fn forget(
		&self,
		request: Request<ForgetRequest>,
	) -> Result<Response<ForgetResponse>, Status> {
		let id = device_of(request.into_inner().device_id, "forgetting")?;
		self.devices.forget(&id).await.map_err(status)?;
		Ok(Response::new(ForgetResponse {}))
	}

	async fn locate(
		&self,
		request: Request<LocateRequest>,
	) -> Result<Response<LocateResponse>, Status> {
		let id = device_of(request.into_inner().device_id, "locating")?;
		self.devices.locate(&id).await.map(Response::new).map_err(status)
	}
}

fn device_of(id: String, what: &str) -> Result<String, Status> {
	if id.is_empty() {
		return Err(Status::invalid_argument(format!("{what} needs a device_id")));
	}

	if id.len() > LONGEST_ID {
		return Err(Status::invalid_argument(format!(
			"a device_id can't be longer than {LONGEST_ID} bytes"
		)));
	}

	Ok(id)
}

fn status(failure: Failure) -> Status {
	match failure {
		Failure::Busy => {
			Status::aborted("the device's memory kept changing while its report was handled")
		}
		Failure::Unknown => Status::not_found("there's no recent location for that device"),
		Failure::Redis(error) => Status::internal(error.to_string()),
		Failure::Map(error) => Status::internal(error.to_string()),
		Failure::Stored(error) => Status::internal(error.to_string()),
	}
}

pub fn now() -> f64 {
	SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64())
}

#[cfg(test)]
mod tests {
	use std::time::Duration;

	use tonic::Code;

	use super::*;
	use crate::devices::IDLE_AFTER;
	use crate::proto::report_response::Result as Outcome;
	use crate::proto::tracking_server::Tracking as _;
	use crate::proto::{Matched, Tracked};
	use crate::testing::{Redis, fix};

	async fn tracking(redis: &Redis) -> Tracking {
		Tracking::new(redis.devices(IDLE_AFTER).await)
	}

	async fn report(tracking: &Tracking, id: &str, meters: f64, seconds: f64) -> ReportResponse {
		let request = ReportRequest { device_id: id.to_string(), fix: Some(fix(meters, seconds)) };

		tracking.report(Request::new(request)).await.unwrap().into_inner()
	}

	async fn drive(tracking: &Tracking, id: &str) -> (Option<Tracked>, Option<Matched>) {
		let (mut now, mut matched) = (None, None);

		for i in 0..15 {
			if let Some(Outcome::Tracked(tracked)) =
				report(tracking, id, 10.0 * i as f64, i as f64 - 15.0).await.result
			{
				matched = tracked.matched.clone().or(matched);
				now = Some(tracked);
			}
		}

		(now, matched)
	}

	fn tracked(response: &ReportResponse) -> bool {
		matches!(response.result, Some(Outcome::Tracked(_)))
	}

	async fn forget(tracking: &Tracking, id: &str) {
		tracking.forget(Request::new(ForgetRequest { device_id: id.to_string() })).await.unwrap();
	}

	async fn locate(tracking: &Tracking, id: &str) -> Result<LocateResponse, Status> {
		let located =
			tracking.locate(Request::new(LocateRequest { device_id: id.to_string() })).await;

		located.map(Response::into_inner)
	}

	#[tokio::test]
	async fn a_drive_along_elm_comes_back_matched_to_it() {
		let Some(redis) = Redis::start() else { return };
		let (_, matched) = drive(&tracking(&redis).await, "car").await;
		let matched = matched.expect("a match");

		assert_eq!(matched.road.unwrap().name, "Elm Street");
		assert!(matched.path.len() >= 2);
	}

	#[tokio::test]
	async fn a_report_out_of_order_is_rejected_with_its_reason() {
		let Some(redis) = Redis::start() else { return };
		let tracking = tracking(&redis).await;
		report(&tracking, "car", 20.0, -5.0).await;

		let Some(Outcome::Rejected(rejected)) = report(&tracking, "car", 10.0, -6.0).await.result
		else {
			panic!("the older report was kept");
		};

		assert_eq!(rejected.reason, "out_of_order");
	}

	#[tokio::test]
	async fn devices_are_tracked_apart_and_can_be_forgotten() {
		let Some(redis) = Redis::start() else { return };
		let tracking = tracking(&redis).await;
		report(&tracking, "car", 20.0, -5.0).await;
		report(&tracking, "bike", 20.0, -5.0).await;

		assert!(
			!tracked(&report(&tracking, "bike", 10.0, -6.0).await),
			"want the older report turned away"
		);

		forget(&tracking, "bike").await;
		assert!(
			tracked(&report(&tracking, "bike", 10.0, -6.0).await),
			"want a forgotten device to start afresh"
		);
	}

	#[tokio::test]
	async fn a_report_without_a_device_is_invalid() {
		let Some(redis) = Redis::start() else { return };
		let request = ReportRequest { device_id: String::new(), fix: Some(fix(0.0, 0.0)) };
		let refused = tracking(&redis).await.report(Request::new(request)).await.unwrap_err();

		assert_eq!(refused.code(), Code::InvalidArgument);
	}

	#[tokio::test]
	async fn a_device_id_that_is_too_long_is_invalid() {
		let Some(redis) = Redis::start() else { return };
		let tracking = tracking(&redis).await;
		let (longest, longer) = ("a".repeat(LONGEST_ID), "a".repeat(LONGEST_ID + 1));

		assert!(tracked(&report(&tracking, &longest, 20.0, -5.0).await));
		assert_eq!(locate(&tracking, &longer).await.unwrap_err().code(), Code::InvalidArgument);
	}

	#[tokio::test]
	async fn two_copies_of_the_server_carry_on_the_same_drive() {
		let Some(redis) = Redis::start() else { return };
		let copies = [tracking(&redis).await, tracking(&redis).await];
		let (mut matched, mut jumps) = (0, 0);

		for i in 0..15 {
			let response = report(&copies[i % 2], "car", 10.0 * i as f64, i as f64 - 15.0).await;

			if let Some(Outcome::Tracked(Tracked { matched: Some(m), .. })) = response.result {
				(matched, jumps) = (matched + 1, jumps + m.jump as usize);
			}
		}

		assert!(matched >= 5 && jumps == 1, "{matched} matched, {jumps} of them jumps");
	}

	#[tokio::test]
	async fn a_device_quiet_for_long_enough_is_forgotten() {
		let Some(redis) = Redis::start() else { return };
		let tracking = Tracking::new(redis.devices(Duration::from_millis(300)).await);
		report(&tracking, "car", 20.0, -5.0).await;

		tokio::time::sleep(Duration::from_millis(400)).await;

		assert!(
			tracked(&report(&tracking, "car", 10.0, -6.0).await),
			"want the device to have started afresh"
		);
	}

	#[tokio::test]
	async fn locating_a_device_gives_its_latest_position() {
		let Some(redis) = Redis::start() else { return };
		let tracking = tracking(&redis).await;
		let (now, matched) = drive(&tracking, "car").await;
		let located = locate(&tracking, "car").await.unwrap();

		assert!(matched.is_some());
		assert_eq!((located.now, located.matched), (now.unwrap().now, matched));
	}

	#[tokio::test]
	async fn locating_an_unknown_or_forgotten_device_is_not_found() {
		let Some(redis) = Redis::start() else { return };
		let tracking = tracking(&redis).await;
		report(&tracking, "car", 20.0, -5.0).await;
		forget(&tracking, "car").await;

		assert_eq!(locate(&tracking, "car").await.unwrap_err().code(), Code::NotFound);
		assert_eq!(locate(&tracking, "bike").await.unwrap_err().code(), Code::NotFound);
	}
}
