use atlas_match::clean::Report;
use atlas_match::smooth::Estimate;
use atlas_match::tracking::{Matched, Update};
use chrono::{DateTime, SecondsFormat};

use crate::messages;
use crate::messages::Location;

const UNKNOWN: f64 = -1.0;

pub fn report_of(location: &Location, received: f64) -> Option<Report> {
	let at = match &location.at {
		Some(at) => seconds_of(at)?,
		None => received,
	};
	let point = atlas_match::Point { latitude: location.latitude, longitude: location.longitude };
	let (speed, speed_accuracy) = (given(location.speed), given(location.speed_accuracy));
	let (heading, heading_accuracy) = (given(location.heading), given(location.heading_accuracy));
	let (accuracy, activity, sample, simulated) =
		(location.accuracy, location.activity.clone(), location.sample, location.simulated);

	Some(Report {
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
	})
}

pub fn tracked_of(update: &Update) -> messages::Tracked {
	let (now, matched) = (estimate_of(&update.smoothed), update.matched.as_ref().map(matched_of));

	messages::Tracked { now, matched, off_road: update.off_road.map(point_of) }
}

fn estimate_of(e: &Estimate) -> messages::Estimate {
	let (at, point) = (timestamp(e.at), point_of(e.point));

	messages::Estimate { at, point, speed: e.speed, heading: e.heading, uncertainty: e.uncertainty }
}

fn matched_of(m: &Matched) -> messages::Matched {
	let road = &m.position.road;
	let road = messages::Road {
		name: road.name.clone(),
		class: road.class.name().to_string(),
		speed_limit: m.limit,
	};
	let (at, position) = (timestamp(m.at), point_of(m.position.point));
	let (path, ahead) = (points_of(&m.path), points_of(&m.ahead));
	let (heading, jump, clear) = (m.heading, m.jump, m.clear);

	messages::Matched { at, position, road, heading, path, jump, ahead, clear }
}

fn point_of(p: atlas_match::Point) -> messages::Point {
	messages::Point { latitude: p.latitude, longitude: p.longitude }
}

fn points_of(line: &[atlas_match::Point]) -> Vec<messages::Point> {
	line.iter().map(|p| point_of(*p)).collect()
}

fn given(value: Option<f64>) -> f64 {
	value.unwrap_or(UNKNOWN)
}

fn seconds_of(at: &str) -> Option<f64> {
	let at = DateTime::parse_from_rfc3339(at).ok()?;

	Some(at.timestamp() as f64 + at.timestamp_subsec_nanos() as f64 / 1e9)
}

pub fn timestamp(seconds: f64) -> String {
	let whole = seconds.floor();
	let nanos = ((seconds - whole) * 1e9).round().min(999_999_999.0);
	let at = DateTime::from_timestamp(whole as i64, nanos as u32).unwrap_or_default();

	at.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn location(at: Option<&str>) -> Location {
		let at = at.map_or(String::new(), |at| format!(r#""at":"{at}","#));

		serde_json::from_str(&format!(
			r#"{{{at}"latitude":37.76,"longitude":-122.49,"accuracy":5}}"#
		))
		.unwrap()
	}

	#[test]
	fn times_go_to_timestamps_and_back() {
		let at = 1_794_916_800.25;

		assert_eq!(timestamp(at), "2026-11-17T12:00:00.250Z");
		assert_eq!(seconds_of(&timestamp(at)), Some(at));
	}

	#[test]
	fn a_location_without_a_speed_or_heading_reports_them_unknown() {
		let report = report_of(&location(Some("1970-01-01T00:00:10.5Z")), 11.0).unwrap();

		assert_eq!((report.at, report.received, report.accuracy), (10.5, 11.0, 5.0));
		assert_eq!(
			(report.speed, report.heading, report.speed_accuracy),
			(UNKNOWN, UNKNOWN, UNKNOWN)
		);
		assert_eq!(report.point, atlas_match::Point { latitude: 37.76, longitude: -122.49 });
	}

	#[test]
	fn a_location_without_a_time_is_taken_as_now() {
		assert_eq!(report_of(&location(None), 11.0).unwrap().at, 11.0);
	}

	#[test]
	fn a_location_with_a_time_that_cant_be_read_is_no_report() {
		assert!(report_of(&location(Some("yesterday")), 11.0).is_none());
	}
}
