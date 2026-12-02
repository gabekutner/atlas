use std::collections::HashMap;
use std::fs;
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime};

use crate::fetch::Fetch;

const TILE: &str = ".tile";
const PART: &str = ".part";

pub struct Cache {
	fetch: Box<dyn Fetch>,
	build: u64,
	dir: PathBuf,
	limit: u64,
	files: Mutex<Files>,
}

#[derive(Default)]
struct Files {
	kept: HashMap<u32, Kept>,
	total: u64,
}

struct Kept {
	size: u64,
	used: Used,
	open: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Used {
	Before(usize),
	At(Instant),
}

impl Cache {
	pub fn open(fetch: Box<dyn Fetch>, build: u64, dir: &Path, limit: u64) -> Result<Cache> {
		let cache = Cache {
			fetch,
			build,
			dir: dir.join(build.to_string()),
			limit,
			files: Mutex::default(),
		};

		fs::create_dir_all(&cache.dir)?;
		remove_other_builds(dir, build)?;

		let mut left = cache.left()?;
		left.sort_by_key(|(_, _, modified)| *modified);

		let mut files = cache.files.lock().unwrap();
		for (order, (id, size, _)) in left.into_iter().enumerate() {
			files.total += size;
			files.kept.insert(id, Kept { size, used: Used::Before(order), open: false });
		}

		cache.trim(&mut files);
		drop(files);

		Ok(cache)
	}

	pub fn hold(&self, id: u32) -> Result<PathBuf> {
		let path = self.path(id);

		if self.files.lock().unwrap().reopen(id) {
			return Ok(path);
		}

		let part = self.dir.join(format!("{id}{TILE}{PART}"));
		let name = format!("{}/{id}{TILE}", self.build);

		if let Err(error) =
			self.fetch.download(&name, &part).and_then(|()| fs::rename(&part, &path))
		{
			let _ = fs::remove_file(&part);
			return Err(error);
		}

		let size = fs::metadata(&path)?.len();
		let mut files = self.files.lock().unwrap();
		files.forget(id);
		files.total += size;
		files.kept.insert(id, Kept { size, used: Used::At(Instant::now()), open: true });
		self.trim(&mut files);

		Ok(path)
	}

	pub fn release(&self, unused: &[(u32, Instant)]) {
		let mut files = self.files.lock().unwrap();

		for (id, used) in unused {
			if let Some(kept) = files.kept.get_mut(id) {
				(kept.used, kept.open) = (Used::At(*used), false);
			}
		}

		self.trim(&mut files);
	}

	pub fn reject(&self, id: u32) {
		self.files.lock().unwrap().forget(id);
		let _ = fs::remove_file(self.path(id));
	}

	pub fn usage(&self) -> (usize, u64) {
		let files = self.files.lock().unwrap();

		(files.kept.len(), files.total)
	}

	fn path(&self, id: u32) -> PathBuf {
		self.dir.join(format!("{id}{TILE}"))
	}

	fn left(&self) -> Result<Vec<(u32, u64, SystemTime)>> {
		let mut left = Vec::new();

		for entry in fs::read_dir(&self.dir)? {
			let entry = entry?;
			let name = entry.file_name().to_string_lossy().to_string();

			if name.ends_with(PART) {
				fs::remove_file(entry.path())?;
				continue;
			}

			let id = name.strip_suffix(TILE).and_then(|id| id.parse().ok());
			if let (Some(id), Ok(found)) = (id, entry.metadata()) {
				left.push((id, found.len(), found.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
			}
		}

		Ok(left)
	}

	fn trim(&self, files: &mut Files) {
		while files.total > self.limit {
			let Some(id) = files.stalest() else {
				return;
			};

			if fs::remove_file(self.path(id))
				.is_err_and(|error| error.kind() != ErrorKind::NotFound)
			{
				return;
			}

			files.forget(id);
		}
	}
}

impl Files {
	fn reopen(&mut self, id: u32) -> bool {
		match self.kept.get_mut(&id) {
			Some(kept) => {
				(kept.used, kept.open) = (Used::At(Instant::now()), true);
				true
			}
			None => false,
		}
	}

	fn forget(&mut self, id: u32) {
		if let Some(kept) = self.kept.remove(&id) {
			self.total -= kept.size;
		}
	}

	fn stalest(&self) -> Option<u32> {
		let closed = self.kept.iter().filter(|(_, kept)| !kept.open);

		closed.min_by_key(|(_, kept)| kept.used).map(|(id, _)| *id)
	}
}

fn remove_other_builds(dir: &Path, build: u64) -> Result<()> {
	for entry in fs::read_dir(dir)? {
		let entry = entry?;
		let name = entry.file_name().to_string_lossy().to_string();
		let other = name.parse::<u64>().is_ok_and(|other| other != build);

		if other && entry.file_type()?.is_dir() {
			fs::remove_dir_all(entry.path())?;
		}
	}

	Ok(())
}
