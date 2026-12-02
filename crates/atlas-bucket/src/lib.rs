mod sign;

use std::fs::File;
use std::io::{self, Error, ErrorKind, Read, Result};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use atlas_reader::fetch::Fetch;
use ureq::Agent;

pub use crate::sign::Keys;

pub const SCHEME: &str = "s3://";

const CONNECT_WITHIN: Duration = Duration::from_secs(10);
const ANSWER_WITHIN: Duration = Duration::from_secs(60);

pub struct Bucket {
	agent: Agent,
	endpoint: String,
	host: String,
	folder: String,
	keys: Keys,
}

impl Bucket {
	pub fn named(named: &str) -> Result<Bucket> {
		let endpoint = required("ATLAS_BUCKET_ENDPOINT")?;
		let (id, secret) = (required("ATLAS_BUCKET_KEY")?, required("ATLAS_BUCKET_SECRET")?);
		let region = std::env::var("ATLAS_BUCKET_REGION").ok().filter(|region| !region.is_empty());

		Bucket::open(&endpoint, named, Keys { id, secret, region: region.unwrap_or("auto".into()) })
	}

	pub fn open(endpoint: &str, named: &str, keys: Keys) -> Result<Bucket> {
		let endpoint = endpoint.trim_end_matches('/');
		let host = endpoint.split_once("://").map(|(_, host)| host).filter(|host| !host.is_empty());
		let Some(host) = host.filter(|host| !host.contains('/')) else {
			let reason = format!("{endpoint:?} is not a bucket endpoint, written as https://host");
			return Err(Error::new(ErrorKind::InvalidInput, reason));
		};

		let Some(folder) = named.strip_prefix(SCHEME).filter(|folder| !folder.is_empty()) else {
			let reason =
				format!("{named:?} is not a bucket, written as s3://bucket or s3://bucket/folder");
			return Err(Error::new(ErrorKind::InvalidInput, reason));
		};

		let within = Agent::config_builder().timeout_connect(Some(CONNECT_WITHIN));
		let agent = within.timeout_global(Some(ANSWER_WITHIN)).build().into();
		let (endpoint, host) = (endpoint.to_string(), host.to_string());
		let folder = format!("/{}/", folder.trim_end_matches('/'));

		Ok(Bucket { agent, endpoint, host, folder, keys })
	}

	pub fn write(&self, name: &str, data: &[u8]) -> Result<()> {
		let path = sign::encoded(&format!("{}{name}", self.folder));
		let signed = self.keys.sign("PUT", &self.host, &path, data, now());
		let request = self
			.agent
			.put(format!("{}{path}", self.endpoint))
			.header("x-amz-date", &signed.stamp)
			.header("x-amz-content-sha256", &signed.hash)
			.header("authorization", &signed.authorization);

		request.send(data).map(|_| ()).map_err(|error| failure("writing", name, error))
	}

	fn get(&self, name: &str) -> Result<impl Read> {
		let path = sign::encoded(&format!("{}{name}", self.folder));
		let signed = self.keys.sign("GET", &self.host, &path, b"", now());
		let request = self
			.agent
			.get(format!("{}{path}", self.endpoint))
			.header("x-amz-date", &signed.stamp)
			.header("x-amz-content-sha256", &signed.hash)
			.header("authorization", &signed.authorization);

		match request.call() {
			Ok(response) => Ok(response.into_body().into_reader()),
			Err(error) => Err(failure("reading", name, error)),
		}
	}
}

impl Fetch for Bucket {
	fn read(&self, name: &str) -> Result<Vec<u8>> {
		let mut data = Vec::new();
		self.get(name)?.read_to_end(&mut data)?;

		Ok(data)
	}

	fn download(&self, name: &str, to: &Path) -> Result<()> {
		io::copy(&mut self.get(name)?, &mut File::create(to)?).map(|_| ())
	}
}

fn required(name: &str) -> Result<String> {
	let value = std::env::var(name).unwrap_or_default();

	if value.is_empty() {
		return Err(Error::new(
			ErrorKind::InvalidInput,
			format!("{name} is needed to use a bucket"),
		));
	}

	Ok(value)
}

fn failure(doing: &str, name: &str, error: ureq::Error) -> Error {
	match error {
		ureq::Error::StatusCode(404) => {
			Error::new(ErrorKind::NotFound, format!("the bucket has no {name}"))
		}
		ureq::Error::StatusCode(401 | 403) => {
			let reason = format!("{doing} {name}: the bucket turned its keys away");
			Error::new(ErrorKind::PermissionDenied, reason)
		}
		other => Error::other(format!("{doing} {name} in the bucket: {other}")),
	}
}

fn now() -> u64 {
	SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
	use super::*;

	fn keys() -> Keys {
		Keys { id: "id".to_string(), secret: "secret".to_string(), region: "auto".to_string() }
	}

	#[test]
	fn a_bucket_is_named_with_its_folder() {
		let plain = Bucket::open("https://account.example.com/", "s3://tiles", keys()).unwrap();
		let nested = Bucket::open("http://localhost:9000", "s3://tiles/usa/", keys()).unwrap();

		assert_eq!(
			(plain.host.as_str(), plain.folder.as_str()),
			("account.example.com", "/tiles/")
		);
		assert_eq!(
			(nested.host.as_str(), nested.folder.as_str()),
			("localhost:9000", "/tiles/usa/")
		);
	}

	#[test]
	fn an_endpoint_or_bucket_written_wrong_is_refused() {
		assert!(Bucket::open("account.example.com", "s3://tiles", keys()).is_err());
		assert!(Bucket::open("https://example.com/path", "s3://tiles", keys()).is_err());
		assert!(Bucket::open("https://example.com", "tiles", keys()).is_err());
		assert!(Bucket::open("https://example.com", "s3://", keys()).is_err());
	}
}
