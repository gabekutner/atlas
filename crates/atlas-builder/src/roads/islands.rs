use std::collections::{BTreeMap, HashMap};

use crate::read::rules::{CAR, ISLAND};

const SMALLEST_MAINLAND: u32 = 100;

pub struct Islands {
	offsets: HashMap<u32, u32>,
	parents: Vec<u32>,
	sizes: Vec<u32>,
}

pub struct Sizes {
	offsets: HashMap<u32, u32>,
	sizes: Vec<u32>,
}

impl Islands {
	pub fn new(counts: &BTreeMap<u32, u32>) -> Islands {
		let mut offsets = HashMap::with_capacity(counts.len());
		let mut total = 0u32;

		for (tile, count) in counts {
			offsets.insert(*tile, total);
			total += count;
		}

		Islands { offsets, parents: (0..total).collect(), sizes: vec![1; total as usize] }
	}

	pub fn join(&mut self, from: (u32, u32), to: (u32, u32)) {
		let (a, b) = (number(&self.offsets, from), number(&self.offsets, to));
		let (a, b) = (self.root(a), self.root(b));

		if a == b {
			return;
		}

		let (big, small) = if self.sizes[a] >= self.sizes[b] { (a, b) } else { (b, a) };
		self.parents[small] = big as u32;
		self.sizes[big] += self.sizes[small];
	}

	fn root(&mut self, mut at: usize) -> usize {
		while self.parents[at] as usize != at {
			let parent = self.parents[at] as usize;
			self.parents[at] = self.parents[parent];
			at = parent;
		}

		at
	}

	pub fn finish(mut self) -> Sizes {
		for at in 0..self.parents.len() {
			self.parents[at] = self.root(at) as u32;
		}

		for at in 0..self.sizes.len() {
			self.sizes[at] = self.sizes[self.parents[at] as usize];
		}

		Sizes { offsets: self.offsets, sizes: self.sizes }
	}
}

impl Sizes {
	pub fn mark(&self, tile: u32, record: &[u8]) -> Vec<u8> {
		let mut record = record.to_vec();
		let from = u32::from_le_bytes(record[0..4].try_into().unwrap());

		if record[13] & CAR != 0
			&& self.sizes[number(&self.offsets, (tile, from))] < SMALLEST_MAINLAND
		{
			record[13] |= ISLAND;
		}

		record
	}
}

fn number(offsets: &HashMap<u32, u32>, (tile, index): (u32, u32)) -> usize {
	(offsets[&tile] + index) as usize
}

#[cfg(test)]
mod tests {
	use super::*;

	fn record(from: u32, flags: u8) -> Vec<u8> {
		let mut record = vec![0u8; 36];
		record[0..4].copy_from_slice(&from.to_le_bytes());
		record[13] = flags;

		record
	}

	#[test]
	fn a_small_piece_is_an_island_and_a_big_one_is_not() {
		let counts = BTreeMap::from([(7, 150), (9, 2)]);
		let mut islands = Islands::new(&counts);

		for index in 0..149 {
			islands.join((7, index), (7, index + 1));
		}

		islands.join((9, 0), (9, 1));
		let sizes = islands.finish();

		assert_eq!(sizes.mark(7, &record(0, CAR))[13], CAR);
		assert_eq!(sizes.mark(9, &record(1, CAR))[13], CAR | ISLAND);
	}

	#[test]
	fn roads_without_cars_are_never_islands() {
		let sizes = Islands::new(&BTreeMap::from([(3, 1)])).finish();

		assert_eq!(sizes.mark(3, &record(0, 4))[13], 4);
	}

	#[test]
	fn joining_across_tiles_counts_both_sides() {
		let counts = BTreeMap::from([(1, 60), (2, 60)]);
		let mut islands = Islands::new(&counts);

		for index in 0..59 {
			islands.join((1, index), (1, index + 1));
			islands.join((2, index), (2, index + 1));
		}

		islands.join((1, 59), (2, 0));
		let sizes = islands.finish();

		assert_eq!(sizes.mark(2, &record(30, CAR))[13], CAR);
	}
}
