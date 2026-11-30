use std::fs::File;
use std::io::{self, BufWriter, Error, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::shared::sort::{Sorted, Sorter};

const OFFSET_BITS: u32 = 39;
const TILE_LIMIT: u32 = 1 << (64 - OFFSET_BITS);
const OFFSET_LIMIT: u64 = 1 << OFFSET_BITS;

pub struct Spool {
	path: PathBuf,
	out: BufWriter<File>,
	offset: u64,
	index: Sorter,
}

impl Spool {
	pub fn create(dir: &Path, name: &str, limit: usize) -> io::Result<Spool> {
		let path = dir.join(name);
		let out = BufWriter::new(File::create(&path)?);
		let index = Sorter::new(dir, &format!("{name}-index"), limit);

		Ok(Spool { path, out, offset: 0, index })
	}

	pub fn add(&mut self, tile: u32, record: &[u8]) -> io::Result<()> {
		if tile >= TILE_LIMIT || self.offset >= OFFSET_LIMIT {
			return Err(Error::other("too many tiles or too much data for one build"));
		}

		self.index.add((tile as u64) << OFFSET_BITS | self.offset)?;
		self.out.write_all(&(record.len() as u32).to_le_bytes())?;
		self.out.write_all(record)?;
		self.offset += 4 + record.len() as u64;

		Ok(())
	}

	pub fn finish(mut self) -> io::Result<Spooled> {
		self.out.flush()?;

		let (file, index) = (File::open(&self.path)?, self.index.finish()?);
		let mut spooled = Spooled { file, index, record: Vec::new(), next: None };
		spooled.advance()?;

		Ok(spooled)
	}
}

pub struct Spooled {
	file: File,
	index: Sorted,
	record: Vec<u8>,
	next: Option<u64>,
}

impl Spooled {
	pub fn tile(&self) -> Option<u32> {
		self.next.map(|key| (key >> OFFSET_BITS) as u32)
	}

	pub fn take(&mut self) -> io::Result<&[u8]> {
		let key = self.next.ok_or(Error::other("nothing left to take"))?;
		self.advance()?;

		let mut length = [0u8; 4];
		self.file.seek(SeekFrom::Start(key % OFFSET_LIMIT))?;
		self.file.read_exact(&mut length)?;
		self.record.resize(u32::from_le_bytes(length) as usize, 0);
		self.file.read_exact(&mut self.record)?;

		Ok(&self.record)
	}

	fn advance(&mut self) -> io::Result<()> {
		self.next = self.index.next()?.map(|(key, _)| key);

		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn groups_records_by_tile_in_the_order_added() {
		let dir = std::env::temp_dir().join(format!("atlas-spool-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();

		let mut spool = Spool::create(&dir, "test", 2).unwrap();
		for (tile, record) in [(7, "a"), (3, "bb"), (7, "ccc"), (3, ""), (9, "d")] {
			spool.add(tile, record.as_bytes()).unwrap();
		}

		let mut spooled = spool.finish().unwrap();
		let mut got = Vec::new();
		while let Some(tile) = spooled.tile() {
			got.push((tile, String::from_utf8(spooled.take().unwrap().to_vec()).unwrap()));
		}

		std::fs::remove_dir_all(&dir).unwrap();
		let want = [(3, "bb"), (3, ""), (7, "a"), (7, "ccc"), (9, "d")];
		assert_eq!(got, want.map(|(tile, record)| (tile, record.to_string())));
	}
}
