use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

const ALGORITHM: &str = "AWS4-HMAC-SHA256";
const SIGNED: &str = "host;x-amz-content-sha256;x-amz-date";
const DAY: u64 = 86_400;

#[derive(Clone)]
pub struct Keys {
	pub id: String,
	pub secret: String,
	pub region: String,
}

pub struct Signed {
	pub stamp: String,
	pub hash: String,
	pub authorization: String,
}

impl Keys {
	pub fn sign(&self, method: &str, host: &str, path: &str, body: &[u8], at: u64) -> Signed {
		let (stamp, hash) = (stamp(at), hex(&Sha256::digest(body)));
		let (date, scope) =
			(&stamp[..8], format!("{}/{}/s3/aws4_request", &stamp[..8], self.region));

		let headers = format!("host:{host}\nx-amz-content-sha256:{hash}\nx-amz-date:{stamp}\n");
		let request = format!("{method}\n{path}\n\n{headers}\n{SIGNED}\n{hash}");
		let signing = format!("{ALGORITHM}\n{stamp}\n{scope}\n{}", hex(&Sha256::digest(request)));

		let steps = [date, self.region.as_str(), "s3", "aws4_request", signing.as_str()];
		let signature = steps.iter().fold(format!("AWS4{}", self.secret).into_bytes(), keyed);
		let credential = format!("{}/{scope}", self.id);
		let authorization = format!(
			"{ALGORITHM} Credential={credential}, SignedHeaders={SIGNED}, Signature={}",
			hex(&signature)
		);

		Signed { stamp, hash, authorization }
	}
}

pub fn encoded(path: &str) -> String {
	let kept = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte);
	let one =
		|byte: u8| if kept(byte) { (byte as char).to_string() } else { format!("%{byte:02X}") };

	path.bytes().map(one).collect()
}

fn keyed(key: Vec<u8>, message: &&str) -> Vec<u8> {
	let mut mac = Hmac::<Sha256>::new_from_slice(&key).expect("a key of any length is taken");
	mac.update(message.as_bytes());

	mac.finalize().into_bytes().to_vec()
}

fn hex(bytes: &[u8]) -> String {
	bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn stamp(at: u64) -> String {
	let (days, seconds) = ((at / DAY) as i64, at % DAY);
	let shifted = days + 719_468;
	let (era, day_of_era) = (shifted.div_euclid(146_097), shifted.rem_euclid(146_097));
	let year_of_era =
		(day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
	let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
	let shifted_month = (5 * day_of_year + 2) / 153;
	let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
	let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
	let year = year_of_era + era * 400 + i64::from(month <= 2);
	let (hour, minute, second) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);

	format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_time_is_stamped_the_way_requests_carry_it() {
		assert_eq!(stamp(0), "19700101T000000Z");
		assert_eq!(stamp(1_369_353_600), "20130524T000000Z");
		assert_eq!(stamp(1_709_251_199), "20240229T235959Z");
		assert_eq!(stamp(1_796_169_600), "20261202T000000Z");
	}

	#[test]
	fn a_request_is_signed_the_way_amazons_own_library_signs_it() {
		let keys =
			Keys { id: "id".to_string(), secret: "secret".to_string(), region: "auto".to_string() };
		let at = 1_796_169_600;
		let read = keys.sign("GET", "account.example.com", "/tiles/42/7.tile", b"", at);
		let written = keys.sign("PUT", "localhost:9000", "/my%20tiles/latest", b"42\n", at);

		assert!(read.authorization.ends_with(
			"Signature=aa78c911b94e0a555e8d5e49858e65cd6adf163fd2e929b76c192719041f0044"
		));
		assert!(written.authorization.ends_with(
			"Signature=1680c6fa9f2b8611cd90d0b2e4d90262d345a80cabaa2678d3ce3501bd8fce43"
		));
		assert!(read.authorization.starts_with(
			"AWS4-HMAC-SHA256 Credential=id/20261202/auto/s3/aws4_request, SignedHeaders=host;"
		));
	}

	#[test]
	fn a_path_keeps_its_slashes_and_escapes_the_rest() {
		assert_eq!(encoded("/tiles/42/7.tile"), "/tiles/42/7.tile");
		assert_eq!(encoded("/my tiles/a+b"), "/my%20tiles/a%2Bb");
	}
}
