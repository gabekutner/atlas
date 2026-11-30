use std::fs;
use std::path::Path;

use crate::places::details::Place;
use crate::shared::grid::Grid;
use crate::shared::manifest;
use crate::shared::spool::Spool;
use crate::{Result, SORT_LIMIT};

const LOCALITIES: &str = "localities";

const MAGIC: &[u8; 4] = b"RBPL";
const VERSION: u16 = 4;
const NOTABLE: u8 = 1;
const LOCALITY: u8 = 2;
const EVERYWHERE: u32 = u32::MAX;

pub struct Places {
	grid: Grid,
	spool: Spool,
	localities: Vec<Place>,
	count: u64,
}

pub struct Written {
	pub places: u64,
	pub tiles: usize,
}

impl Places {
	pub fn create(work: &Path, grid: Grid) -> Result<Places> {
		let spool = Spool::create(work, "places", SORT_LIMIT)?;

		Ok(Places { grid, spool, localities: Vec::new(), count: 0 })
	}

	pub fn add(&mut self, place: Place) -> Result<()> {
		self.spool.add(self.grid.tile(place.latitude, place.longitude), &encode(&place))?;
		self.count += 1;

		if place.details.locality {
			self.localities.push(place);
		}

		Ok(())
	}

	pub fn write(self, dir: &Path, build: u64) -> Result<Written> {
		let Places { grid, spool, localities, count } = self;
		fs::create_dir_all(dir)?;

		let everywhere: Vec<u8> = localities.iter().flat_map(encode).collect();
		write_file(&dir.join(LOCALITIES), build, EVERYWHERE, localities.len(), &everywhere)?;

		let (mut spooled, mut written, mut records) = (spool.finish()?, Vec::new(), Vec::new());
		while let Some(tile) = spooled.tile() {
			let mut members = 0;
			records.clear();

			while spooled.tile() == Some(tile) {
				records.extend(spooled.take()?);
				members += 1;
			}

			write_file(&dir.join(format!("{tile}.tile")), build, tile, members, &records)?;
			written.push(tile);
		}

		fs::write(dir.join(manifest::NAME), manifest::encode(build, grid.size(), 1, &written))?;

		Ok(Written { places: count, tiles: written.len() })
	}
}

fn write_file(path: &Path, build: u64, tile: u32, count: usize, records: &[u8]) -> Result<()> {
	let mut bytes = encode_header(build, tile, count);
	bytes.extend(records);

	Ok(fs::write(path, bytes)?)
}

fn encode_header(build: u64, tile: u32, count: usize) -> Vec<u8> {
	let mut bytes = MAGIC.to_vec();
	bytes.extend(VERSION.to_le_bytes());
	bytes.extend(build.to_le_bytes());
	bytes.extend(tile.to_le_bytes());
	bytes.extend((count as u32).to_le_bytes());

	bytes
}

fn encode(place: &Place) -> Vec<u8> {
	let details = &place.details;
	let flags =
		if details.notable { NOTABLE } else { 0 } | if details.locality { LOCALITY } else { 0 };
	let mut bytes = Vec::new();
	bytes.extend(place.latitude.to_le_bytes());
	bytes.extend(place.longitude.to_le_bytes());
	bytes.push(flags);
	bytes.extend(details.population.to_le_bytes());

	for text in [&details.name, &details.kind, &details.number, &details.street] {
		let kept = &text.as_bytes()[..text.len().min(u16::MAX as usize)];
		bytes.extend((kept.len() as u16).to_le_bytes());
		bytes.extend(kept);
	}

	bytes
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::places::details::Details;

	fn scratch(name: &str) -> std::path::PathBuf {
		let dir = std::env::temp_dir().join(format!("atlas-{name}-{}", std::process::id()));
		fs::create_dir_all(&dir).unwrap();

		dir
	}

	#[test]
	fn a_place_is_written_with_its_point_flags_and_texts() {
		let bytes = encode(&Details::new("Ab", "cafe", "", "C").at(-7, 9));
		let texts = [2, 0, b'A', b'b', 4, 0, b'c', b'a', b'f', b'e', 0, 0, 1, 0, b'C'];
		let notable = Details { notable: true, ..Details::new("A", "", "", "") };
		let paris = Details { locality: true, ..Details::new("Paris", "city", "", "") };

		assert_eq!(&bytes[..13], &[249, 255, 255, 255, 9, 0, 0, 0, 0, 0, 0, 0, 0]);
		assert_eq!(&bytes[13..], &texts);
		assert_eq!(encode(&notable.at(0, 0))[8], NOTABLE);
		assert_eq!(encode(&paris.at(0, 0))[8], LOCALITY);
		assert_eq!(&encode_header(5, 7, 3)[..6], &[b'R', b'B', b'P', b'L', 4, 0]);
		assert_eq!(&encode_header(5, 7, 3)[14..22], &[7, 0, 0, 0, 3, 0, 0, 0]);
	}

	#[test]
	fn places_are_written_into_the_tile_they_sit_in() {
		let (work, dir) = (scratch("places-work"), scratch("places"));
		let grid = Grid::new(2_500_000).unwrap();
		let (france, california) = ((488_566_000, 23_522_000), (378_199_000, -1_224_783_000));
		let paris = Details { locality: true, ..Details::new("Paris", "city", "", "") };
		let cafe = Details::new("Café de Flore", "cafe", "172", "Saint-Germain");
		let bridge = Details::new("Golden Gate Bridge", "bridge", "", "");
		let (paris, cafe) = (paris.at(france.0, france.1), cafe.at(france.0, france.1 - 20_000));
		let bridge = bridge.at(california.0, california.1);

		let mut places = Places::create(&work, grid).unwrap();
		for place in [paris, bridge, cafe] {
			places.add(place).unwrap();
		}

		let written = places.write(&dir, 5).unwrap();
		let tile = dir.join(format!("{}.tile", grid.tile(france.0, france.1)));
		let france = fs::read(tile).unwrap();
		let localities = fs::read(dir.join(LOCALITIES)).unwrap();
		let _ = (fs::remove_dir_all(&work), fs::remove_dir_all(&dir));

		assert_eq!((written.places, written.tiles), (3, 2));
		assert_eq!(&france[18..22], &[2, 0, 0, 0]);
		assert_eq!(&localities[14..22], &[255, 255, 255, 255, 1, 0, 0, 0]);
	}
}
