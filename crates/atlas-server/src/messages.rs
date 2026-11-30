use pbjson_types::Timestamp;
use serde::{Deserialize, Serialize};

use crate::proto::Tracked;

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Message {
	#[serde(rename = "type")]
	pub kind: String,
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
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub expires: Option<Timestamp>,
}

impl Message {
	pub fn named(kind: &str) -> Message {
		Message { kind: kind.to_string(), ..Message::default() }
	}

	pub fn update(device: &str, tracked: Tracked) -> Message {
		Message { device: device.to_string(), tracked: Some(tracked), ..Message::named("update") }
	}

	pub fn forgotten(device: &str) -> Message {
		Message { device: device.to_string(), ..Message::named("forgotten") }
	}

	pub fn authorized(expires: Timestamp) -> Message {
		Message { expires: Some(expires), ..Message::named("authorized") }
	}

	pub fn failure(reason: &str, devices: Vec<String>) -> Message {
		Message { reason: reason.to_string(), devices, ..Message::named("error") }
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
		let failure =
			Message::failure("the token doesn't allow these devices", vec!["car".to_string()]);

		assert_eq!(Message::named("heartbeat").encoded(), r#"{"type":"heartbeat"}"#);
		assert_eq!(
			failure.encoded(),
			r#"{"type":"error","devices":["car"],"reason":"the token doesn't allow these devices"}"#
		);
	}

	#[test]
	fn a_message_from_a_viewer_is_read() {
		let read: Message =
			serde_json::from_str(r#"{"type":"subscribe","devices":["car","bike"]}"#).unwrap();

		assert_eq!(
			(read.kind.as_str(), read.devices),
			("subscribe", vec!["car".to_string(), "bike".to_string()])
		);
	}
}
