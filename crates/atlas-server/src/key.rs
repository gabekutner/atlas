use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use subtle::ConstantTimeEq;

pub struct Key {
	wanted: Vec<u8>,
}

impl Key {
	pub fn new(key: &str) -> Key {
		Key { wanted: format!("Bearer {key}").into_bytes() }
	}

	pub fn check(&self, headers: &HeaderMap) -> Result<(), &'static str> {
		let given = headers.get(AUTHORIZATION).map(|value| value.as_bytes());

		match given {
			Some(given) if bool::from(given.ct_eq(&self.wanted)) => Ok(()),
			Some(_) => Err("the key isn't valid"),
			None => Err("a request needs a key"),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn check(authorization: Option<&str>) -> Result<(), &'static str> {
		let mut headers = HeaderMap::new();

		if let Some(authorization) = authorization {
			headers.insert(AUTHORIZATION, authorization.parse().unwrap());
		}

		Key::new("right").check(&headers)
	}

	#[test]
	fn a_request_with_the_key_goes_through() {
		assert!(check(Some("Bearer right")).is_ok());
	}

	#[test]
	fn a_request_with_no_key_or_another_key_is_turned_away() {
		let refused = [None, Some("Bearer wrong"), Some("right"), Some("Bearer right ")];

		for authorization in refused {
			assert!(check(authorization).is_err(), "{authorization:?}");
		}
	}
}
