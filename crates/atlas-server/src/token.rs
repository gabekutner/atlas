use jsonwebtoken::dangerous::insecure_decode_claims;
use jsonwebtoken::errors::{Error, ErrorKind};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Grant {
	pub devices: Vec<String>,
	pub exp: u64,
}

#[derive(Deserialize)]
struct Issued {
	iss: String,
}

pub struct Keys {
	key: DecodingKey,
	validation: Validation,
}

impl Keys {
	pub fn new(secret: &[u8]) -> Result<Keys, Error> {
		let mut validation = Validation::new(Algorithm::HS256);
		(validation.leeway, validation.validate_aud) = (0, false);
		validation.set_required_spec_claims(&["exp"]);

		Ok(Keys { key: DecodingKey::from_secret(secret)?, validation })
	}

	pub fn check(&self, token: &str) -> Result<Grant, &'static str> {
		decode::<Grant>(token, &self.key, &self.validation).map(|data| data.claims).map_err(refusal)
	}
}

pub fn issuer(token: &str) -> Option<String> {
	insecure_decode_claims::<Issued>(token).ok().map(|issued| issued.iss)
}

fn refusal(error: Error) -> &'static str {
	match error.kind() {
		ErrorKind::ExpiredSignature => "the token expired",
		_ => "the token isn't valid",
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::testing::{PROJECT, token};

	#[test]
	fn a_token_says_which_devices_it_allows() {
		let grant = Keys::new(b"secret").unwrap().check(&token(b"secret", &["car"], 60)).unwrap();

		assert_eq!(grant.devices, ["car"]);
	}

	#[test]
	fn a_token_names_the_project_that_issued_it() {
		assert_eq!(issuer(&token(b"secret", &["car"], 60)).as_deref(), Some(PROJECT));
		assert_eq!(issuer("not a token"), None);
	}

	#[test]
	fn a_token_that_is_expired_or_signed_with_another_secret_is_refused() {
		let keys = Keys::new(b"secret").unwrap();

		assert_eq!(keys.check(&token(b"secret", &["car"], -1)).unwrap_err(), "the token expired");
		assert_eq!(
			keys.check(&token(b"other", &["car"], 60)).unwrap_err(),
			"the token isn't valid"
		);
		assert_eq!(keys.check("not a token").unwrap_err(), "the token isn't valid");
	}
}
