use axum::extract::rejection::{BytesRejection, PathRejection};
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};

use crate::devices::Failure;
use crate::messages::Message;

const BUSY: &str = "Too many locations arrived for this device at once. Send the request again.";
const UNKNOWN: &str = "There is no recent location for this device.";

#[derive(Debug)]
pub struct Refusal {
	status: StatusCode,
	code: &'static str,
	message: String,
}

impl Refusal {
	pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Refusal {
		Refusal { status, code, message: message.into() }
	}

	pub fn invalid(code: &'static str, message: impl Into<String>) -> Refusal {
		Refusal::new(StatusCode::BAD_REQUEST, code, message)
	}

	pub fn unauthorized(code: &'static str, message: &str) -> Refusal {
		Refusal::new(StatusCode::UNAUTHORIZED, code, message)
	}

	pub fn internal(error: impl std::fmt::Display) -> Refusal {
		eprintln!("a request failed: {error}");

		Refusal::new(StatusCode::INTERNAL_SERVER_ERROR, "internal_error", "Something went wrong.")
	}
}

impl IntoResponse for Refusal {
	fn into_response(self) -> Response {
		(self.status, Json(Message::failure(self.code, &self.message, Vec::new()))).into_response()
	}
}

impl From<Failure> for Refusal {
	fn from(failure: Failure) -> Refusal {
		match failure {
			Failure::Busy => Refusal::new(StatusCode::SERVICE_UNAVAILABLE, "busy", BUSY),
			Failure::Unknown => Refusal::new(StatusCode::NOT_FOUND, "device_not_found", UNKNOWN),
			Failure::Redis(error) => Refusal::internal(error),
			Failure::Map(error) => Refusal::internal(error),
			Failure::Stored(error) => Refusal::internal(error),
		}
	}
}

impl From<sqlx::Error> for Refusal {
	fn from(error: sqlx::Error) -> Refusal {
		Refusal::internal(error)
	}
}

impl From<BytesRejection> for Refusal {
	fn from(rejection: BytesRejection) -> Refusal {
		if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
			let message = "The request body is too large.";

			return Refusal::new(StatusCode::PAYLOAD_TOO_LARGE, "body_too_large", message);
		}

		Refusal::invalid("invalid_body", "The request body can't be read.")
	}
}

impl From<PathRejection> for Refusal {
	fn from(_: PathRejection) -> Refusal {
		Refusal::invalid("invalid_device_id", "The device ID can't be read.")
	}
}

impl From<WebSocketUpgradeRejection> for Refusal {
	fn from(_: WebSocketUpgradeRejection) -> Refusal {
		let message = "This endpoint only accepts WebSocket connections.";

		Refusal::new(StatusCode::UPGRADE_REQUIRED, "upgrade_required", message)
	}
}

pub fn guarded(router: Router) -> Router {
	router.fallback(not_found).method_not_allowed_fallback(wrong_method)
}

async fn not_found() -> Refusal {
	Refusal::new(StatusCode::NOT_FOUND, "not_found", "There is no endpoint at this path.")
}

async fn wrong_method() -> Refusal {
	let message = "This endpoint doesn't accept this HTTP method.";

	Refusal::new(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed", message)
}
