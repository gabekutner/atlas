pub mod cache;
pub mod fetch;
pub mod grid;
pub mod manifest;
pub mod tile;

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::cache::Cache;
use crate::fetch::Fetch;
use crate::grid::Grid;
use crate::manifest::Manifest;
use crate::tile::Tile;

pub const LATEST: &str = "latest";

const RETRY_AFTER: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Point {
	pub latitude: f64,
	pub longitude: f64,
}

pub struct Tiles {
	from: From,
	grid: Grid,
	build: u64,
	present: HashSet<u32>,
	keep: Duration,
	loaded: Mutex<HashMap<u32, Arc<Slot>>>,
}

enum From {
	Folder(PathBuf),
	Bucket(Cache),
}

struct Slot {
	state: Mutex<State>,
}

struct State {
	tile: Option<Arc<Tile>>,
	used: Instant,
	failed: Option<(Instant, ErrorKind, String)>,
}

impl Tiles {
	pub fn open(dir: &Path, keep: Duration) -> Result<Tiles> {
		let data = fs::read(dir.join(manifest::NAME)).map_err(missing_manifest)?;

		Ok(Tiles::of(From::Folder(dir.to_path_buf()), Manifest::read(&data)?, keep))
	}

	pub fn fetched(
		fetch: Box<dyn Fetch>,
		cache: &Path,
		limit: u64,
		keep: Duration,
	) -> Result<Tiles> {
		let latest = String::from_utf8_lossy(&fetch.read(LATEST)?).trim().to_string();
		let Ok(build) = latest.parse::<u64>() else {
			let reason = format!("the bucket's latest file holds {latest:?}, not a build number");
			return Err(manifest::malformed(reason));
		};

		let read = Manifest::read(&fetch.read(&format!("{build}/{}", manifest::NAME))?)?;
		if read.build != build {
			let reason =
				format!("latest names build {build}, but its manifest is for {}", read.build);
			return Err(manifest::malformed(reason));
		}

		Ok(Tiles::of(From::Bucket(Cache::open(fetch, build, cache, limit)?), read, keep))
	}

	fn of(from: From, read: Manifest, keep: Duration) -> Tiles {
		let (grid, present) = (Grid::new(read.size, read.bins), read.tiles.into_iter().collect());

		Tiles { from, grid, build: read.build, present, keep, loaded: Mutex::default() }
	}

	pub fn grid(&self) -> Grid {
		self.grid
	}

	pub fn build(&self) -> u64 {
		self.build
	}

	pub fn tile(&self, id: u32) -> Result<Option<Arc<Tile>>> {
		if !self.present.contains(&id) {
			return Ok(None);
		}

		let slot = self.slot(id);
		let mut state = slot.state.lock().unwrap();
		state.used = Instant::now();

		if let Some(tile) = &state.tile {
			return Ok(Some(Arc::clone(tile)));
		}

		if let Some((at, kind, reason)) = &state.failed
			&& at.elapsed() < RETRY_AFTER
		{
			return Err(Error::new(*kind, reason.clone()));
		}

		match self.read(id) {
			Ok(tile) => {
				let tile = Arc::new(tile);
				(state.tile, state.failed) = (Some(Arc::clone(&tile)), None);

				Ok(Some(tile))
			}
			Err(error) => {
				state.failed = Some((Instant::now(), error.kind(), error.to_string()));

				Err(error)
			}
		}
	}

	pub fn loaded(&self) -> (usize, usize) {
		let loaded = self.loaded.lock().unwrap();
		let sizes = loaded.values().filter_map(|slot| slot.size());

		sizes.fold((0, 0), |(count, bytes), size| (count + 1, bytes + size))
	}

	pub fn cached(&self) -> (usize, u64) {
		match &self.from {
			From::Folder(_) => (0, 0),
			From::Bucket(cache) => cache.usage(),
		}
	}

	fn slot(&self, id: u32) -> Arc<Slot> {
		let mut loaded = self.loaded.lock().unwrap();
		let now = Instant::now();
		let others = loaded.iter().filter(|(other, _)| **other != id);
		let idle: Vec<u32> =
			others.filter(|(_, slot)| slot.idle(now, self.keep)).map(|(id, _)| *id).collect();
		let unused: Vec<(u32, Instant)> =
			idle.into_iter().filter_map(|id| Some((id, loaded.remove(&id)?.mapped()?))).collect();

		let state = State { tile: None, used: now, failed: None };
		let slot = Arc::clone(loaded.entry(id).or_insert_with(|| Arc::new(Slot::new(state))));
		drop(loaded);

		if let From::Bucket(cache) = &self.from {
			cache.release(&unused);
		}

		slot
	}

	fn read(&self, id: u32) -> Result<Tile> {
		let path = match &self.from {
			From::Folder(dir) => dir.join(format!("{id}.tile")),
			From::Bucket(cache) => cache.hold(id)?,
		};

		let tile = Tile::map(&path).and_then(|tile| named(tile, id));

		if let (Err(_), From::Bucket(cache)) = (&tile, &self.from) {
			cache.reject(id);
		}

		tile
	}
}

impl Slot {
	fn new(state: State) -> Slot {
		Slot { state: Mutex::new(state) }
	}

	fn idle(self: &Arc<Slot>, now: Instant, keep: Duration) -> bool {
		let Ok(state) = self.state.try_lock() else {
			return false;
		};

		let held = state.tile.as_ref().is_some_and(|tile| Arc::strong_count(tile) > 1);
		let failing = state.failed.as_ref().is_some_and(|(at, ..)| at.elapsed() < RETRY_AFTER);

		Arc::strong_count(self) == 1 && !held && !failing && now - state.used >= keep
	}

	fn mapped(&self) -> Option<Instant> {
		let state = self.state.lock().unwrap();

		state.tile.as_ref().map(|_| state.used)
	}

	fn size(&self) -> Option<usize> {
		let state = self.state.try_lock().ok()?;

		state.tile.as_ref().map(|tile| tile.size())
	}
}

fn named(tile: Tile, id: u32) -> Result<Tile> {
	if tile.id != id {
		let reason = format!("the file for tile {id} holds tile {}", tile.id);
		return Err(manifest::malformed(reason));
	}

	Ok(tile)
}

fn missing_manifest(error: Error) -> Error {
	let reason = format!("{error}: a tiles folder needs the manifest atlas-builder writes");

	Error::new(error.kind(), reason)
}

#[cfg(test)]
mod tests {
	use std::sync::atomic::{AtomicUsize, Ordering};

	use super::*;
	use crate::tile::tests::tile;

	struct Stored {
		dir: PathBuf,
		downloads: Arc<AtomicUsize>,
	}

	impl Fetch for Stored {
		fn read(&self, name: &str) -> Result<Vec<u8>> {
			fs::read(self.dir.join(name))
		}

		fn download(&self, name: &str, to: &Path) -> Result<()> {
			self.downloads.fetch_add(1, Ordering::Relaxed);

			fs::copy(self.dir.join(name), to).map(|_| ())
		}
	}

	fn bucket(name: &str, latest: &str) -> (PathBuf, PathBuf) {
		let dir = std::env::temp_dir().join(format!("atlas-bucket-{name}-{}", std::process::id()));
		let (stored, cache) = (dir.join("stored"), dir.join("cache"));
		let _ = fs::remove_dir_all(&dir);
		fs::create_dir_all(stored.join("42")).unwrap();
		fs::create_dir_all(&cache).unwrap();

		let mut listing = b"RDBM".to_vec();
		listing.extend(2u16.to_le_bytes());
		listing.extend(2u16.to_le_bytes());
		listing.extend(2_500_000u32.to_le_bytes());
		listing.extend(3u32.to_le_bytes());
		listing.extend(42u64.to_le_bytes());
		listing.extend([5u32.to_le_bytes(), 6u32.to_le_bytes(), 8u32.to_le_bytes()].concat());
		fs::write(stored.join("latest"), latest).unwrap();
		fs::write(stored.join("42").join("manifest"), listing).unwrap();
		fs::write(stored.join("42").join("5.tile"), tile(5)).unwrap();
		fs::write(stored.join("42").join("6.tile"), tile(6)).unwrap();

		(stored, cache)
	}

	fn fetched(stored: &Path, cache: &Path, limit: u64) -> (Result<Tiles>, Arc<AtomicUsize>) {
		let downloads = Arc::new(AtomicUsize::new(0));
		let from = Stored { dir: stored.to_path_buf(), downloads: Arc::clone(&downloads) };

		(Tiles::fetched(Box::new(from), cache, limit, Duration::ZERO), downloads)
	}

	#[test]
	fn a_tile_from_a_bucket_is_downloaded_once_and_kept_on_disk() {
		let (stored, cache) = bucket("once", "42\n");
		let (tiles, downloads) = fetched(&stored, &cache, 1 << 20);
		let tiles = tiles.unwrap();

		assert_eq!((tiles.build(), tiles.cached()), (42, (0, 0)));
		assert_eq!(tiles.tile(5).unwrap().unwrap().id, 5);
		assert_eq!(tiles.tile(5).unwrap().unwrap().id, 5);
		assert_eq!(downloads.load(Ordering::Relaxed), 1);
		assert_eq!(tiles.cached(), (1, tile(5).len() as u64));

		let (again, downloads) = fetched(&stored, &cache, 1 << 20);
		assert_eq!(again.unwrap().tile(5).unwrap().unwrap().id, 5);
		assert_eq!(downloads.load(Ordering::Relaxed), 0, "a restart downloaded a tile it had");
	}

	#[test]
	fn a_cache_over_its_limit_drops_the_tile_unused_for_longest() {
		let (stored, cache) = bucket("limit", "42");
		let (tiles, downloads) = fetched(&stored, &cache, tile(5).len() as u64);
		let tiles = tiles.unwrap();

		let held = tiles.tile(5).unwrap().unwrap();
		drop(tiles.tile(6).unwrap());
		assert_eq!(tiles.cached().0, 2, "a tile in use was dropped");

		drop(held);
		drop(tiles.tile(6).unwrap());
		assert_eq!(tiles.cached().0, 1);
		assert!(
			!cache.join("42").join("5.tile").exists() && cache.join("42").join("6.tile").exists()
		);

		drop(tiles.tile(5).unwrap());
		assert_eq!(downloads.load(Ordering::Relaxed), 3);
	}

	#[test]
	fn a_tile_that_fails_to_download_is_not_tried_again_straight_away() {
		let (stored, cache) = bucket("failing", "42");
		let (tiles, downloads) = fetched(&stored, &cache, 1 << 20);
		let tiles = tiles.unwrap();

		assert!(tiles.tile(8).is_err() && tiles.tile(8).is_err());
		assert_eq!(downloads.load(Ordering::Relaxed), 1);
		assert_eq!(tiles.cached(), (0, 0));
		assert_eq!(fs::read_dir(cache.join("42")).unwrap().count(), 0, "a part file was left");
	}

	#[test]
	fn a_bucket_whose_latest_is_not_its_manifests_build_is_refused() {
		let (stored, cache) = bucket("mismatch", "42");
		fs::create_dir_all(stored.join("7")).unwrap();
		fs::copy(stored.join("42").join("manifest"), stored.join("7").join("manifest")).unwrap();
		fs::write(stored.join("latest"), "7").unwrap();
		assert!(fetched(&stored, &cache, 1 << 20).0.is_err());

		fs::write(stored.join("latest"), "soon").unwrap();
		assert!(fetched(&stored, &cache, 1 << 20).0.err().unwrap().to_string().contains("soon"));
	}

	#[test]
	fn opening_a_new_build_clears_the_cache_of_older_ones() {
		let (stored, cache) = bucket("older", "42");
		fs::create_dir_all(cache.join("41")).unwrap();
		fs::write(cache.join("41").join("5.tile"), tile(5)).unwrap();
		fs::write(cache.join("notes"), "kept").unwrap();

		fetched(&stored, &cache, 1 << 20).0.unwrap();

		assert!(!cache.join("41").exists() && cache.join("notes").exists());
	}

	fn folder(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("atlas-reader-{name}-{}", std::process::id()));
		fs::create_dir_all(&dir).unwrap();

		let mut listing = b"RDBM".to_vec();
		listing.extend(2u16.to_le_bytes());
		listing.extend(2u16.to_le_bytes());
		listing.extend(2_500_000u32.to_le_bytes());
		listing.extend(2u32.to_le_bytes());
		listing.extend(42u64.to_le_bytes());
		listing.extend([5u32.to_le_bytes(), 6u32.to_le_bytes()].concat());
		fs::write(dir.join("manifest"), listing).unwrap();
		fs::write(dir.join("5.tile"), tile(5)).unwrap();
		fs::write(dir.join("6.tile"), tile(7)).unwrap();

		dir
	}

	#[test]
	fn loads_a_tile_once_and_hands_out_the_same_one() {
		let dir = folder("once");
		let tiles = Tiles::open(&dir, Duration::from_secs(60)).unwrap();
		let (first, again) = (tiles.tile(5).unwrap().unwrap(), tiles.tile(5).unwrap().unwrap());
		let _ = fs::remove_dir_all(&dir);

		assert_eq!(tiles.build(), 42);
		assert!(Arc::ptr_eq(&first, &again));
		assert_eq!(tiles.loaded().0, 1);
	}

	#[test]
	fn a_tile_not_in_the_build_is_none() {
		let dir = folder("absent");
		let tiles = Tiles::open(&dir, Duration::from_secs(60)).unwrap();
		let absent = tiles.tile(9).unwrap();
		let _ = fs::remove_dir_all(&dir);

		assert!(absent.is_none());
	}

	#[test]
	fn a_tile_nobody_holds_is_let_go() {
		let dir = folder("let-go");
		let tiles = Tiles::open(&dir, Duration::ZERO).unwrap();
		let held = tiles.tile(5).unwrap().unwrap();
		drop(tiles.tile(5).unwrap());

		assert_eq!(tiles.loaded().0, 1);
		drop(held);
		let _ = tiles.tile(5).unwrap();
		let _ = fs::remove_dir_all(&dir);

		assert_eq!(tiles.loaded().0, 1);
	}

	#[test]
	fn a_file_holding_the_wrong_tile_is_refused() {
		let dir = folder("wrong");
		let tiles = Tiles::open(&dir, Duration::from_secs(60)).unwrap();
		let wrong = tiles.tile(6);
		let _ = fs::remove_dir_all(&dir);

		assert!(wrong.is_err());
	}

	#[test]
	fn a_folder_without_a_manifest_says_so() {
		let missing = Tiles::open(Path::new("/nowhere/atlas"), Duration::ZERO);

		assert!(missing.err().unwrap().to_string().contains("manifest"));
	}
}
