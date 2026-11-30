use std::collections::HashMap;

use crate::read::controls::Control;
use crate::read::points::Point;

const MAGIC: &[u8; 4] = b"RDBK";
const VERSION: u16 = 11;
const SEGMENT: u32 = 36;
const CONTROL: usize = 8;
const SHARE_UNITS: f64 = 1e9;
const NO_NAME: u32 = u32::MAX;
const LONGEST_NAME: usize = u16::MAX as usize;

pub const AT_END: u32 = 1 << 31;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Address {
	pub tile: u32,
	pub index: u32,
}

pub fn encode_point(latitude: i32, longitude: i32) -> [u8; 8] {
	let mut record = [0u8; 8];
	record[0..4].copy_from_slice(&latitude.to_le_bytes());
	record[4..8].copy_from_slice(&longitude.to_le_bytes());

	record
}

#[derive(Clone, Copy)]
pub struct Segment {
	pub from: u32,
	pub to: Address,
	pub road: [u8; 4],
	pub centimeters: u32,
	pub headings: [u8; 2],
}

impl Segment {
	pub fn encode(self, out: &mut Vec<u8>, bends: &[Point], controls: &[Control], name: &str) {
		out.extend(self.from.to_le_bytes());
		out.extend(self.to.tile.to_le_bytes());
		out.extend(self.to.index.to_le_bytes());
		out.extend(self.road);
		out.extend(self.centimeters.to_le_bytes());
		out.extend([self.headings[0], self.headings[1], 0, 0]);
		out.extend((bends.len() as u32).to_le_bytes());
		out.extend((controls.len() as u32).to_le_bytes());

		for bend in bends {
			out.extend(encode_point(bend.latitude, bend.longitude));
		}

		for control in controls {
			out.extend(units(control.share).to_le_bytes());
			out.extend([control.kind, control.directions, 0, 0]);
		}

		out.extend(name.as_bytes());
	}
}

pub fn units(share: f64) -> u32 {
	(share * SHARE_UNITS).round() as u32
}

pub fn encode_entry(key: u32, segment: Address) -> [u8; 12] {
	let mut record = [0u8; 12];
	record[0..4].copy_from_slice(&key.to_le_bytes());
	record[4..8].copy_from_slice(&segment.tile.to_le_bytes());
	record[8..12].copy_from_slice(&segment.index.to_le_bytes());

	record
}

#[derive(Default)]
pub struct TileBuilder {
	junctions: Vec<u8>,
	segments: Vec<u8>,
	shapes: Vec<u8>,
	controls: Vec<u8>,
	names: Vec<u8>,
	offsets: HashMap<Vec<u8>, u32>,
	bins: Vec<[u8; 12]>,
	links: Vec<[u8; 12]>,
	turns: Vec<[u32; 5]>,
}

impl TileBuilder {
	pub fn junction(&mut self, record: &[u8]) {
		self.junctions.extend(record);
	}

	pub fn segment(&mut self, record: &[u8]) {
		let bends = u32::from_le_bytes(record[24..28].try_into().unwrap()) as usize;
		let controls = u32::from_le_bytes(record[28..32].try_into().unwrap()) as usize;
		let shape_end = 32 + bends * 8;
		let control_end = shape_end + controls * CONTROL;
		let name = self.name(&record[control_end..]);

		self.segments.extend(&record[0..12]);
		self.segments.extend((self.shapes.len() as u32 / 8).to_le_bytes());
		self.segments.extend(name.to_le_bytes());
		self.segments.extend(&record[12..20]);
		self.segments.extend((self.controls.len() as u32 / CONTROL as u32).to_le_bytes());
		self.segments.extend(&record[20..24]);
		self.shapes.extend(&record[32..shape_end]);
		self.controls.extend(&record[shape_end..control_end]);
	}

	pub fn bin(&mut self, record: &[u8]) {
		self.bins.push(record.try_into().unwrap());
	}

	pub fn link(&mut self, record: &[u8]) {
		self.links.push(record.try_into().unwrap());
	}

	pub fn turn(&mut self, record: &[u8]) {
		let mut turn = [0u32; 5];

		for (i, part) in turn.iter_mut().enumerate() {
			*part = u32::from_le_bytes(record[i * 4..i * 4 + 4].try_into().unwrap());
		}

		self.turns.push(turn);
	}

	pub fn junction_count(&self) -> u32 {
		self.junctions.len() as u32 / 8
	}

	pub fn segment_count(&self) -> u32 {
		self.segments.len() as u32 / SEGMENT
	}

	pub fn finish(&mut self, id: u32, size: u32, bins_per_side: u16) -> Vec<u8> {
		let junctions = self.junction_count();
		let bins = bins_per_side as u32 * bins_per_side as u32;

		self.turns.sort_unstable();
		self.turns.dedup();

		let mut tile = Vec::new();
		tile.extend(MAGIC);
		tile.extend(VERSION.to_le_bytes());
		tile.extend(bins_per_side.to_le_bytes());
		tile.extend(id.to_le_bytes());
		tile.extend(size.to_le_bytes());
		tile.extend(junctions.to_le_bytes());
		tile.extend(self.segment_count().to_le_bytes());
		tile.extend((self.shapes.len() as u32 / 8).to_le_bytes());
		tile.extend((self.names.len() as u32).to_le_bytes());
		tile.extend((self.bins.len() as u32).to_le_bytes());
		tile.extend((self.links.len() as u32).to_le_bytes());
		tile.extend((self.controls.len() as u32 / CONTROL as u32).to_le_bytes());
		tile.extend((self.turns.len() as u32).to_le_bytes());

		tile.append(&mut self.junctions);
		tile.append(&mut self.segments);
		tile.append(&mut self.shapes);
		tile.append(&mut self.controls);
		tile.append(&mut self.names);
		self.offsets.clear();
		index(&mut tile, &mut self.bins, bins);
		index(&mut tile, &mut self.links, junctions);

		for part in self.turns.drain(..).flatten() {
			tile.extend(part.to_le_bytes());
		}

		tile
	}

	fn name(&mut self, name: &[u8]) -> u32 {
		if name.is_empty() || name.len() > LONGEST_NAME {
			return NO_NAME;
		}

		if let Some(offset) = self.offsets.get(name) {
			return *offset;
		}

		let offset = self.names.len() as u32;
		self.names.extend((name.len() as u16).to_le_bytes());
		self.names.extend(name);
		self.offsets.insert(name.to_vec(), offset);

		offset
	}
}

fn index(tile: &mut Vec<u8>, records: &mut Vec<[u8; 12]>, keys: u32) {
	records.sort_by_key(key_of);
	let mut entry = 0;

	for key in 0..=keys {
		while entry < records.len() && key_of(&records[entry]) < key {
			entry += 1;
		}

		tile.extend((entry as u32).to_le_bytes());
	}

	for record in records.drain(..) {
		tile.extend(&record[4..12]);
	}
}

fn key_of(record: &[u8; 12]) -> u32 {
	u32::from_le_bytes(record[0..4].try_into().unwrap())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn lays_out_a_tile_and_stores_each_name_once() {
		let mut builder = TileBuilder::default();
		builder.junction(&encode_point(10, 20));
		builder.junction(&encode_point(30, 40));

		let bend = Point { latitude: 15, longitude: 25, index: u32::MAX, control: 0 };
		let light = Control { share: 0.25, kind: 1, directions: 3 };
		let road = [6, 7, 40, 0];
		let mut record = Vec::new();
		let to = Address { tile: 5, index: 1 };
		let first = Segment { from: 0, to, road, centimeters: 1234, headings: [64, 70] };
		first.encode(&mut record, &[bend], &[], "Elm");
		builder.segment(&record);

		record.clear();
		let to = Address { tile: 5, index: 0 };
		let second = Segment { from: 1, to, road, centimeters: 5, headings: [0, 0] };
		second.encode(&mut record, &[], &[light], "Elm");
		builder.segment(&record);

		record.clear();
		let to = Address { tile: 6, index: 9 };
		let third = Segment { from: 1, to, road, centimeters: 6, headings: [0, 0] };
		third.encode(&mut record, &[], &[], "");
		builder.segment(&record);

		builder.bin(&encode_entry(300, Address { tile: 5, index: 2 }));
		builder.bin(&encode_entry(1, Address { tile: 5, index: 0 }));
		builder.bin(&encode_entry(300, Address { tile: 6, index: 7 }));
		builder.link(&encode_entry(1, Address { tile: 5, index: AT_END }));
		builder.link(&encode_entry(0, Address { tile: 5, index: 0 }));

		for turn in [[1u32, 5, 2, 5, 1], [0, 5, 0, 6, 3], [1, 5, 2, 5, 1], [1, 5, 1, 5, 2]] {
			builder.turn(&turn.map(u32::to_le_bytes).concat());
		}

		let tile = builder.finish(5, 2_500_000, 20);
		let names = 2 + 3;
		let bins = 48 + 2 * 8 + 3 * 36 + 8 + 8 + names;
		let links = bins + 401 * 4 + 3 * 8;
		let turns = links + 3 * 4 + 2 * 8;
		assert_eq!(tile.len(), turns + 3 * 20);
		assert_eq!(u16::from_le_bytes([tile[4], tile[5]]), 11);
		assert_eq!(&tile[0..4], b"RDBK");
		assert_eq!(u32_at(&tile, 16), 2);
		assert_eq!(u32_at(&tile, 20), 3);
		assert_eq!(u32_at(&tile, 24), 1);
		assert_eq!(u32_at(&tile, 28), names as u32);
		assert_eq!(u32_at(&tile, 32), 3);
		assert_eq!(u32_at(&tile, 36), 2);
		assert_eq!(u32_at(&tile, 40), 1);
		assert_eq!(u32_at(&tile, 44), 3);

		for (i, turn) in [[0, 5, 0, 6, 3], [1, 5, 1, 5, 2], [1, 5, 2, 5, 1]].iter().enumerate() {
			for (part, want) in turn.iter().enumerate() {
				assert_eq!(u32_at(&tile, turns + i * 20 + part * 4), *want);
			}
		}

		for (bin, start) in [(0, 0), (1, 0), (2, 1), (300, 1), (301, 3), (400, 3)] {
			assert_eq!(u32_at(&tile, bins + bin * 4), start);
		}

		let entries = bins + 401 * 4;
		assert_eq!((u32_at(&tile, entries), u32_at(&tile, entries + 4)), (5, 0));
		assert_eq!((u32_at(&tile, entries + 8), u32_at(&tile, entries + 12)), (5, 2));
		assert_eq!((u32_at(&tile, entries + 16), u32_at(&tile, entries + 20)), (6, 7));

		for (junction, start) in [(0, 0), (1, 1), (2, 2)] {
			assert_eq!(u32_at(&tile, links + junction * 4), start);
		}

		assert_eq!(u32_at(&tile, links + 3 * 4 + 4), 0);
		assert_eq!(u32_at(&tile, links + 3 * 4 + 12), AT_END);

		let segments = 48 + 2 * 8;
		assert_eq!(u32_at(&tile, segments + 12), 0);
		assert_eq!(u32_at(&tile, segments + 16), 0);
		assert_eq!(&tile[segments + 20..segments + 24], &road);
		assert_eq!(u32_at(&tile, segments + 24), 1234);
		assert_eq!(u32_at(&tile, segments + 28), 0);
		assert_eq!(&tile[segments + 32..segments + 36], &[64, 70, 0, 0]);
		assert_eq!(u32_at(&tile, segments + 36 + 12), 1);
		assert_eq!(u32_at(&tile, segments + 36 + 16), 0);
		assert_eq!(u32_at(&tile, segments + 36 + 28), 0);
		assert_eq!(u32_at(&tile, segments + 72 + 16), NO_NAME);
		assert_eq!(u32_at(&tile, segments + 72 + 28), 1);

		let controls = segments + 3 * 36 + 8;
		assert_eq!(u32_at(&tile, controls), 250_000_000);
		assert_eq!(&tile[controls + 4..controls + 8], &[1, 3, 0, 0]);
		assert_eq!(&tile[bins - 3..bins], b"Elm");
	}

	fn u32_at(bytes: &[u8], at: usize) -> u32 {
		u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
	}
}
