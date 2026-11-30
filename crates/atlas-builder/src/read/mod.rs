pub mod controls;
pub mod points;
pub mod restrictions;
pub mod rules;

use osmpbf::{BlobDecode, BlobReader, PrimitiveBlock};

use crate::Result;

pub trait Pass {
	fn block(&mut self, block: &PrimitiveBlock) -> Result<()>;
}

pub fn scan<P: Pass>(extract: &str, pass: &mut P) -> Result<()> {
	for blob in BlobReader::from_path(extract)? {
		if let BlobDecode::OsmData(block) = blob?.decode()? {
			pass.block(&block)?;
		}
	}

	Ok(())
}

pub struct Tags<'a> {
	pairs: Vec<(&'a str, &'a str)>,
}

impl<'a> Tags<'a> {
	pub fn new(pairs: Vec<(&'a str, &'a str)>) -> Tags<'a> {
		Tags { pairs }
	}

	pub fn get(&self, key: &str) -> &'a str {
		self.pairs.iter().find(|(k, _)| *k == key).map_or("", |(_, v)| v)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_missing_tag_reads_as_empty() {
		let tags = Tags::new(vec![("highway", "residential"), ("name", "Market Street")]);

		assert_eq!(tags.get("name"), "Market Street");
		assert_eq!(tags.get("maxspeed"), "");
	}
}
