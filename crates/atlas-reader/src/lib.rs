pub mod grid;
pub mod manifest;
pub mod tile;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::grid::Grid;
use crate::manifest::Manifest;
use crate::tile::Tile;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub latitude: f64,
    pub longitude: f64,
}

pub struct Tiles {
    dir: PathBuf,
    grid: Grid,
    build: u64,
    present: HashSet<u32>,
    keep: Duration,
    loaded: Mutex<HashMap<u32, (Arc<Tile>, Instant)>>,
}

impl Tiles {
    pub fn open(dir: &Path, keep: Duration) -> Result<Tiles> {
        let data = fs::read(dir.join(manifest::NAME)).map_err(missing_manifest)?;
        let read = Manifest::read(&data)?;
        let (grid, present) = (Grid::new(read.size, read.bins), read.tiles.into_iter().collect());
        let (dir, loaded) = (dir.to_path_buf(), Mutex::default());

        Ok(Tiles { dir, grid, build: read.build, present, keep, loaded })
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

        let mut loaded = self.loaded.lock().unwrap();
        let now = Instant::now();
        loaded.retain(|_, (tile, used)| Arc::strong_count(tile) > 1 || now - *used < self.keep);

        if let Some((tile, used)) = loaded.get_mut(&id) {
            *used = now;
            return Ok(Some(Arc::clone(tile)));
        }

        let tile = Arc::new(self.read(id)?);
        loaded.insert(id, (Arc::clone(&tile), now));

        Ok(Some(tile))
    }

    pub fn loaded(&self) -> (usize, usize) {
        let loaded = self.loaded.lock().unwrap();

        (loaded.len(), loaded.values().map(|(tile, _)| tile.size()).sum())
    }

    fn read(&self, id: u32) -> Result<Tile> {
        let data = fs::read(self.dir.join(format!("{id}.tile")))?;
        let tile = Tile::open(data)?;

        if tile.id != id {
            let reason = format!("the file for tile {id} holds tile {}", tile.id);
            return Err(manifest::malformed(reason));
        }

        Ok(tile)
    }
}

fn missing_manifest(error: Error) -> Error {
    let reason = format!("{error}: a tiles folder needs the manifest atlas-builder writes");

    Error::new(error.kind(), reason)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::tests::tile;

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
