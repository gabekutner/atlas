use std::io::Result;
use std::path::Path;

pub trait Fetch: Send + Sync {
	fn read(&self, name: &str) -> Result<Vec<u8>>;
	fn download(&self, name: &str, to: &Path) -> Result<()>;
}
