use subtle::ConstantTimeEq;
use tonic::service::Interceptor;
use tonic::{Request, Status};

#[derive(Clone)]
pub struct Key {
	wanted: Vec<u8>,
}

impl Key {
	pub fn new(key: &str) -> Key {
		Key { wanted: format!("Bearer {key}").into_bytes() }
	}
}

impl Interceptor for Key {
	fn call(&mut self, request: Request<()>) -> Result<Request<()>, Status> {
		let given = request.metadata().get("authorization").map(|value| value.as_bytes());

		match given {
			Some(given) if bool::from(given.ct_eq(&self.wanted)) => Ok(request),
			Some(_) => Err(Status::unauthenticated("the key isn't valid")),
			None => Err(Status::unauthenticated("a call needs a key")),
		}
	}
}

#[cfg(test)]
mod tests {
	use tonic::Code;

	use super::*;

	fn call(authorization: Option<&str>) -> Result<Request<()>, Status> {
		let mut request = Request::new(());

		if let Some(authorization) = authorization {
			request.metadata_mut().insert("authorization", authorization.parse().unwrap());
		}

		Key::new("right").call(request)
	}

	#[test]
	fn a_call_with_the_key_goes_through() {
		assert!(call(Some("Bearer right")).is_ok());
	}

	#[test]
	fn a_call_with_no_key_or_another_key_is_turned_away() {
		let refused = [None, Some("Bearer wrong"), Some("right"), Some("Bearer right ")];

		for authorization in refused {
			let status = call(authorization).unwrap_err();
			assert_eq!(status.code(), Code::Unauthenticated, "{authorization:?}");
		}
	}
}
