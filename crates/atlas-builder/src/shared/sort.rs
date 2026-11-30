use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

pub struct Sorter {
	dir: PathBuf,
	name: String,
	limit: usize,
	buffer: Vec<u64>,
	runs: Vec<PathBuf>,
}

impl Sorter {
	pub fn new(dir: &Path, name: &str, limit: usize) -> Sorter {
		let (dir, name) = (dir.to_path_buf(), name.to_string());

		Sorter { dir, name, limit, buffer: Vec::new(), runs: Vec::new() }
	}

	pub fn add(&mut self, value: u64) -> io::Result<()> {
		self.buffer.push(value);

		if self.buffer.len() >= self.limit {
			self.spill()?;
		}

		Ok(())
	}

	pub fn finish(mut self) -> io::Result<Sorted> {
		if !self.buffer.is_empty() {
			self.spill()?;
		}

		Sorted::open(&self.runs)
	}

	fn spill(&mut self) -> io::Result<()> {
		self.buffer.sort_unstable();

		let path = self.dir.join(format!("{}-{}", self.name, self.runs.len()));
		let mut out = BufWriter::new(File::create(&path)?);

		for value in &self.buffer {
			out.write_all(&value.to_le_bytes())?;
		}

		out.flush()?;
		self.buffer.clear();
		self.runs.push(path);

		Ok(())
	}
}

pub struct Sorted {
	runs: Vec<BufReader<File>>,
	heads: BinaryHeap<Reverse<(u64, usize)>>,
}

impl Sorted {
	fn open(paths: &[PathBuf]) -> io::Result<Sorted> {
		let mut sorted = Sorted { runs: Vec::new(), heads: BinaryHeap::new() };

		for path in paths {
			sorted.runs.push(BufReader::new(File::open(path)?));
			sorted.refill(sorted.runs.len() - 1)?;
		}

		Ok(sorted)
	}

	pub fn next(&mut self) -> io::Result<Option<(u64, u64)>> {
		let Some(Reverse((value, run))) = self.heads.pop() else {
			return Ok(None);
		};

		self.refill(run)?;
		let mut count = 1;

		while let Some(&Reverse((next, run))) = self.heads.peek() {
			if next != value {
				break;
			}

			self.heads.pop();
			self.refill(run)?;
			count += 1;
		}

		Ok(Some((value, count)))
	}

	fn refill(&mut self, run: usize) -> io::Result<()> {
		let mut bytes = [0u8; 8];

		match self.runs[run].read_exact(&mut bytes) {
			Ok(()) => self.heads.push(Reverse((u64::from_le_bytes(bytes), run))),
			Err(error) if error.kind() == ErrorKind::UnexpectedEof => {}
			Err(error) => return Err(error),
		}

		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn merges_runs_in_order_and_counts_repeats() {
		let dir = std::env::temp_dir().join(format!("atlas-sort-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();

		let mut sorter = Sorter::new(&dir, "test", 3);
		for value in [9, 2, 7, 2, 5, 1, 9, 4, 8, 3, 3, 6] {
			sorter.add(value).unwrap();
		}

		let mut sorted = sorter.finish().unwrap();
		let mut got = Vec::new();
		while let Some(value) = sorted.next().unwrap() {
			got.push(value);
		}

		std::fs::remove_dir_all(&dir).unwrap();
		assert_eq!(
			got,
			vec![(1, 1), (2, 2), (3, 2), (4, 1), (5, 1), (6, 1), (7, 1), (8, 1), (9, 2)]
		);
	}
}
