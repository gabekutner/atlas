use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Message {
	#[serde(rename = "type")]
	pub kind: String,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub code: String,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub message: String,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub token: String,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub devices: Vec<String>,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub device: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub tracked: Option<Tracked>,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub reason: String,
	#[serde(default, skip_serializing_if = "String::is_empty")]
	pub expires: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
	pub at: Option<String>,
	pub latitude: f64,
	pub longitude: f64,
	pub accuracy: f64,
	pub speed: Option<f64>,
	pub speed_accuracy: Option<f64>,
	pub heading: Option<f64>,
	pub heading_accuracy: Option<f64>,
	#[serde(default)]
	pub activity: String,
	#[serde(default)]
	pub sample: bool,
	#[serde(default)]
	pub simulated: bool,
}

#[derive(Debug, Deserialize)]
pub struct Batch {
	pub locations: Vec<Location>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tracked {
	pub now: Estimate,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub matched: Option<Matched>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub off_road: Option<Point>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Estimate {
	pub at: String,
	pub point: Point,
	pub speed: f64,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub heading: Option<f64>,
	pub uncertainty: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Matched {
	pub at: String,
	pub position: Point,
	pub road: Road,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub heading: Option<f64>,
	pub path: Vec<Point>,
	pub jump: bool,
	pub ahead: Vec<Point>,
	pub clear: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Road {
	pub name: String,
	pub class: String,
	pub speed_limit: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Point {
	pub latitude: f64,
	pub longitude: f64,
}

impl Message {
	pub fn named(kind: &str) -> Message {
		Message { kind: kind.to_string(), ..Message::default() }
	}

	pub fn update(device: &str, tracked: Tracked) -> Message {
		Message { device: device.to_string(), tracked: Some(tracked), ..Message::named("update") }
	}

	pub fn rejected(device: &str, reason: &str) -> Message {
		let (device, reason) = (device.to_string(), reason.to_string());

		Message { device, reason, ..Message::named("rejected") }
	}

	pub fn forgotten(device: &str) -> Message {
		Message { device: device.to_string(), ..Message::named("forgotten") }
	}

	pub fn authorized(expires: String) -> Message {
		Message { expires, ..Message::named("authorized") }
	}

	pub fn failure(code: &str, message: &str, devices: Vec<String>) -> Message {
		let (code, message) = (code.to_string(), message.to_string());

		Message { code, message, devices, ..Message::named("error") }
	}

	pub fn encoded(&self) -> String {
		serde_json::to_string(self).expect("a message can always be encoded")
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_the_parts_a_message_has_are_written() {
		let message = "The token doesn't allow these devices.";
		let failure = Message::failure("devices_not_allowed", message, vec!["car".to_string()]);

		assert_eq!(Message::named("heartbeat").encoded(), r#"{"type":"heartbeat"}"#);
		assert_eq!(
			failure.encoded(),
			r#"{"type":"error","code":"devices_not_allowed","message":"The token doesn't allow these devices.","devices":["car"]}"#
		);
	}

	#[test]
	fn a_message_from_a_client_is_read() {
		let read: Message =
			serde_json::from_str(r#"{"type":"subscribe","devices":["car","bike"]}"#).unwrap();

		assert_eq!(
			(read.kind.as_str(), read.devices),
			("subscribe", vec!["car".to_string(), "bike".to_string()])
		);
	}

	#[test]
	fn a_location_needs_only_a_point_and_an_accuracy() {
		let read: Location =
			serde_json::from_str(r#"{"latitude":37.76,"longitude":-122.49,"accuracy":8}"#).unwrap();

		assert_eq!((read.latitude, read.longitude, read.accuracy), (37.76, -122.49, 8.0));
		assert!(read.at.is_none() && read.speed.is_none() && read.activity.is_empty());
	}
}
