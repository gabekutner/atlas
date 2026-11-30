use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use memmap2::Mmap;

const RECORD: usize = 21;
const NONE: u32 = u32::MAX;
const UNITS_PER_DEGREE: f64 = 1e7;
const METERS_PER_DEGREE: f64 = 111_319.49;

#[derive(Clone, Copy)]
pub struct Point {
	pub latitude: i32,
	pub longitude: i32,
	pub index: u32,
	pub control: u8,
}

impl Point {
	pub fn plain(latitude: i32, longitude: i32) -> Point {
		Point { latitude, longitude, index: NONE, control: 0 }
	}

	pub fn is_junction(self) -> bool {
		self.index != NONE
	}

	pub fn meters_to(self, other: Point) -> f64 {
		let (east, north) = self.offset_to(other);

		east.hypot(north) * METERS_PER_DEGREE
	}

	pub fn bearing_to(self, other: Point) -> f64 {
		let (east, north) = self.offset_to(other);

		east.atan2(north).to_degrees().rem_euclid(360.0)
	}

	fn offset_to(self, other: Point) -> (f64, f64) {
		let north = (other.latitude as f64 - self.latitude as f64) / UNITS_PER_DEGREE;
		let mut east = (other.longitude as f64 - self.longitude as f64) / UNITS_PER_DEGREE;

		if east > 180.0 {
			east -= 360.0;
		}

		if east < -180.0 {
			east += 360.0;
		}

		let middle = (self.latitude as f64 + other.latitude as f64) / 2.0 / UNITS_PER_DEGREE;

		(east * middle.to_radians().cos(), north)
	}
}

pub fn length(points: &[Point]) -> f64 {
	points.windows(2).map(|pair| pair[0].meters_to(pair[1])).sum()
}

pub struct PointWriter {
	out: BufWriter<File>,
}

impl PointWriter {
	pub fn create(path: &Path) -> io::Result<PointWriter> {
		Ok(PointWriter { out: BufWriter::new(File::create(path)?) })
	}

	pub fn add(&mut self, id: u64, point: Point) -> io::Result<()> {
		self.out.write_all(&id.to_le_bytes())?;
		self.out.write_all(&point.latitude.to_le_bytes())?;
		self.out.write_all(&point.longitude.to_le_bytes())?;
		self.out.write_all(&point.index.to_le_bytes())?;
		self.out.write_all(&[point.control])
	}

	pub fn finish(mut self) -> io::Result<()> {
		self.out.flush()
	}
}

pub struct PointTable {
	map: Mmap,
}

impl PointTable {
	pub fn open(path: &Path) -> io::Result<PointTable> {
		let map = unsafe { Mmap::map(&File::open(path)?)? };

		Ok(PointTable { map })
	}

	pub fn find(&self, id: u64) -> Option<Point> {
		let (mut low, mut high) = (0, self.map.len() / RECORD);

		while low < high {
			let middle = low + (high - low) / 2;
			let record = &self.map[middle * RECORD..(middle + 1) * RECORD];
			let found = u64::from_le_bytes(record[0..8].try_into().unwrap());

			if found == id {
				return Some(decode(record));
			}

			if found < id {
				low = middle + 1;
			} else {
				high = middle;
			}
		}

		None
	}
}

fn decode(record: &[u8]) -> Point {
	let latitude = i32::from_le_bytes(record[8..12].try_into().unwrap());
	let longitude = i32::from_le_bytes(record[12..16].try_into().unwrap());
	let index = u32::from_le_bytes(record[16..20].try_into().unwrap());

	Point { latitude, longitude, index, control: record[20] }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn measures_north_and_east_in_meters() {
		let corner = Point::plain(377_500_000, -1_224_500_000);
		let north = corner.meters_to(Point::plain(377_510_000, -1_224_500_000));
		let east = corner.meters_to(Point::plain(377_500_000, -1_224_490_000));

		assert!((north - 111.32).abs() < 0.01, "north = {north}");
		assert!((east - 88.02).abs() < 0.01, "east = {east}");
	}

	#[test]
	fn measures_the_short_way_over_the_date_line() {
		let west = Point::plain(0, 1_799_995_000);
		let across = west.meters_to(Point::plain(0, -1_799_995_000));

		assert!((across - 111.32).abs() < 0.01, "across = {across}");
	}

	#[test]
	fn bearings_go_clockwise_from_north() {
		let here = Point::plain(0, 0);

		assert_eq!(here.bearing_to(Point::plain(1_000, 0)).round(), 0.0);
		assert_eq!(here.bearing_to(Point::plain(0, 1_000)).round(), 90.0);
		assert_eq!(here.bearing_to(Point::plain(-1_000, 0)).round(), 180.0);
	}

	#[test]
	fn finds_points_by_id_in_the_written_table() {
		let path = std::env::temp_dir().join(format!("atlas-points-{}", std::process::id()));
		let mut writer = PointWriter::create(&path).unwrap();
		for (id, latitude) in [(3, 30), (8, 80), (12, 120)] {
			writer.add(id, Point::plain(latitude, 0)).unwrap();
		}
		writer.finish().unwrap();

		let table = PointTable::open(&path).unwrap();
		std::fs::remove_file(&path).unwrap();

		assert_eq!(table.find(8).map(|point| point.latitude), Some(80));
		assert!(table.find(5).is_none());
		assert!(!table.find(12).unwrap().is_junction());
	}
}
