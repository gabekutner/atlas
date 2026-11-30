use atlas_match::Point;
use atlas_match::clean::{Reason, Report};
use atlas_match::smooth::Estimate;
use atlas_match::tracking::{Matched, Update};
use pbjson_types::Timestamp;

use crate::proto;
use crate::proto::report_response::Result as Outcome;

const UNKNOWN: f64 = -1.0;

pub fn report_of(fix: &proto::Fix, received: f64) -> Report {
	let (at, point) = (fix.at.as_ref().map_or(0.0, seconds_of), point_from(fix.point.as_ref()));
	let (speed, speed_accuracy) = (given(fix.speed), given(fix.speed_accuracy));
	let (heading, heading_accuracy) = (given(fix.heading), given(fix.heading_accuracy));
	let (accuracy, activity, sample, simulated) =
		(fix.accuracy, fix.activity.clone(), fix.sample, fix.simulated);

	Report {
		at,
		received,
		point,
		accuracy,
		speed,
		speed_accuracy,
		heading,
		heading_accuracy,
		activity,
		sample,
		simulated,
	}
}

pub fn rejected(reason: Reason) -> proto::ReportResponse {
	let rejected = proto::Rejected { reason: reason.name().to_string() };

	proto::ReportResponse { result: Some(Outcome::Rejected(rejected)) }
}

pub fn tracked(tracked: proto::Tracked) -> proto::ReportResponse {
	proto::ReportResponse { result: Some(Outcome::Tracked(tracked)) }
}

pub fn tracked_of(update: &Update) -> proto::Tracked {
	let (now, matched) = (estimate_of(&update.smoothed), update.matched.as_ref().map(matched_of));

	proto::Tracked { now: Some(now), matched, off_road: update.off_road.map(point_of) }
}

fn estimate_of(e: &Estimate) -> proto::Estimate {
	let (at, point) = (Some(timestamp(e.at)), Some(point_of(e.point)));

	proto::Estimate { at, point, speed: e.speed, heading: e.heading, uncertainty: e.uncertainty }
}

fn matched_of(m: &Matched) -> proto::Matched {
	let road = &m.position.road;
	let road = proto::Road {
		name: road.name.clone(),
		class: road.class.name().to_string(),
		speed_limit: m.limit,
	};
	let (at, position, road) =
		(Some(timestamp(m.at)), Some(point_of(m.position.point)), Some(road));
	let (path, ahead) = (points_of(&m.path), points_of(&m.ahead));
	let (heading, jump, clear, on_route) = (m.heading, m.jump, m.clear, m.on_route);

	proto::Matched {
		at,
		position,
		road,
		heading,
		path,
		jump,
		ahead,
		clear,
		on_route,
		progress: None,
	}
}

fn point_of(p: Point) -> proto::Point {
	proto::Point { latitude: p.latitude, longitude: p.longitude }
}

fn points_of(line: &[Point]) -> Vec<proto::Point> {
	line.iter().map(|p| point_of(*p)).collect()
}

fn point_from(p: Option<&proto::Point>) -> Point {
	p.map_or(Point { latitude: 0.0, longitude: 0.0 }, |p| Point {
		latitude: p.latitude,
		longitude: p.longitude,
	})
}

fn given(value: Option<f64>) -> f64 {
	value.unwrap_or(UNKNOWN)
}

fn seconds_of(t: &Timestamp) -> f64 {
	t.seconds as f64 + t.nanos as f64 / 1e9
}

pub fn timestamp(seconds: f64) -> Timestamp {
	let whole = seconds.floor();
	let nanos = ((seconds - whole) * 1e9).round().min(999_999_999.0);

	Timestamp { seconds: whole as i64, nanos: nanos as i32 }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn times_go_to_timestamps_and_back() {
		let at = 1_794_916_800.25;

		assert_eq!(timestamp(at), Timestamp { seconds: 1_794_916_800, nanos: 250_000_000 });
		assert_eq!(seconds_of(&timestamp(at)), at);
	}

	#[test]
	fn a_fix_without_a_speed_or_heading_reports_them_unknown() {
		let point = Some(proto::Point { latitude: 37.76, longitude: -122.49 });
		let fix =
			proto::Fix { at: Some(timestamp(10.5)), point, accuracy: 5.0, ..proto::Fix::default() };
		let report = report_of(&fix, 11.0);

		assert_eq!((report.at, report.received, report.accuracy), (10.5, 11.0, 5.0));
		assert_eq!(
			(report.speed, report.heading, report.speed_accuracy),
			(UNKNOWN, UNKNOWN, UNKNOWN)
		);
		assert_eq!(report.point, Point { latitude: 37.76, longitude: -122.49 });
	}

	#[test]
	fn a_rejection_carries_the_reasons_name() {
		let Some(Outcome::Rejected(rejected)) = rejected(Reason::OutOfOrder).result else {
			panic!("not a rejection");
		};

		assert_eq!(rejected.reason, "out_of_order");
	}
}
