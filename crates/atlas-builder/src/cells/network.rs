use std::collections::{BTreeMap, HashMap};

use crate::cells::costs;
use crate::read::controls::Control;
use crate::roads::tile::Address;

pub struct Junction {
	pub tile: u32,
	pub index: u32,
	pub latitude: i32,
	pub longitude: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Road {
	pub tile: u32,
	pub index: u32,
	pub meters: f32,
	pub class: u8,
	pub flags: u8,
	pub speed: u8,
	pub headings: [u8; 2],
	pub waits: [f32; 2],
}

pub struct Network {
	offsets: HashMap<u32, u32>,
	pub junctions: Vec<(i32, i32)>,
	pub edges: Vec<(u32, u32)>,
	pub roads: Vec<Road>,
}

pub struct Adjacent {
	starts: Vec<u32>,
	neighbors: Vec<u32>,
}

impl Road {
	pub fn new(
		at: Address,
		road: [u8; 4],
		centimeters: u32,
		headings: [u8; 2],
		along: &[Control],
	) -> Road {
		let (tile, index, meters) = (at.tile, at.index, centimeters as f32 / 100.0);
		let (class, flags, speed) = (road[0], road[1], road[2]);

		Road { tile, index, meters, class, flags, speed, headings, waits: costs::waits(along) }
	}

	#[cfg(test)]
	pub fn street(index: u32, heading: u8) -> Road {
		let (flags, headings) = (crate::read::rules::CAR, [heading; 2]);

		Road { tile: 0, index, meters: 100.0, class: 6, flags, speed: 0, headings, waits: [0.0; 2] }
	}
}

impl Network {
	pub fn new(per_tile: &BTreeMap<u32, u32>) -> Network {
		let mut offsets = HashMap::with_capacity(per_tile.len());
		let mut total = 0u32;

		for (tile, count) in per_tile {
			offsets.insert(*tile, total);
			total += count;
		}

		let (junctions, edges, roads) = (vec![(0, 0); total as usize], Vec::new(), Vec::new());

		Network { offsets, junctions, edges, roads }
	}

	pub fn add(&mut self, from: Junction, to: Junction, road: Road) {
		let (a, b) = (self.number(&from), self.number(&to));
		self.junctions[a as usize] = (from.latitude, from.longitude);
		self.junctions[b as usize] = (to.latitude, to.longitude);

		if a != b {
			self.edges.push((a, b));
			self.roads.push(road);
		}
	}

	fn number(&self, junction: &Junction) -> u32 {
		self.offsets[&junction.tile] + junction.index
	}
}

impl Adjacent {
	pub fn nodes(size: usize, edges: &[(u32, u32)]) -> Adjacent {
		let mut adjacent = Adjacent::empty(size, edges);
		adjacent.fill(edges, |_, a, b| (b, a));

		adjacent
	}

	pub fn roads(size: usize, edges: &[(u32, u32)]) -> Adjacent {
		let mut adjacent = Adjacent::empty(size, edges);
		adjacent.fill(edges, |road, _, _| (road, road));

		adjacent
	}

	pub fn of(&self, node: u32) -> &[u32] {
		&self.neighbors
			[self.starts[node as usize] as usize..self.starts[node as usize + 1] as usize]
	}

	fn empty(size: usize, edges: &[(u32, u32)]) -> Adjacent {
		let mut starts = vec![0u32; size + 1];
		for &(a, b) in edges {
			starts[a as usize + 1] += 1;
			starts[b as usize + 1] += 1;
		}

		for i in 0..size {
			starts[i + 1] += starts[i];
		}

		Adjacent { starts, neighbors: vec![0u32; edges.len() * 2] }
	}

	fn fill(&mut self, edges: &[(u32, u32)], listed: impl Fn(u32, u32, u32) -> (u32, u32)) {
		let mut next = self.starts.clone();

		for (road, &(a, b)) in edges.iter().enumerate() {
			let (at_a, at_b) = listed(road as u32, a, b);
			self.neighbors[next[a as usize] as usize] = at_a;
			next[a as usize] += 1;
			self.neighbors[next[b as usize] as usize] = at_b;
			next[b as usize] += 1;
		}
	}
}

#[cfg(test)]
pub mod tests {
	use super::*;

	fn corner(columns: u32, row: u32, column: u32) -> Junction {
		let (latitude, longitude) = (row as i32 * 10_000, column as i32 * 10_000);

		Junction { tile: 0, index: row * columns + column, latitude, longitude }
	}

	pub fn grid(rows: u32, columns: u32) -> Network {
		let mut network = Network::new(&BTreeMap::from([(0, rows * columns)]));

		for r in 0..rows {
			for c in 0..columns {
				if c + 1 < columns {
					let road = Road::street(r * columns + c, 64);
					network.add(corner(columns, r, c), corner(columns, r, c + 1), road);
				}

				if r + 1 < rows {
					let road = Road::street(r * columns + c, 0);
					network.add(corner(columns, r, c), corner(columns, r + 1, c), road);
				}
			}
		}

		network
	}

	pub fn joined(columns: u32, row: u32, from: u32, to: u32) -> (Junction, Junction) {
		(corner(columns, row, from), corner(columns, row, to))
	}

	#[test]
	fn lists_each_intersections_neighbours_and_roads() {
		let network = grid(2, 2);
		let (nodes, roads) =
			(Adjacent::nodes(4, &network.edges), Adjacent::roads(4, &network.edges));

		assert_eq!(nodes.of(0), &[1, 2]);
		assert_eq!(nodes.of(3), &[1, 2]);
		assert_eq!(roads.of(0), &[0, 1]);
		assert_eq!(roads.of(3), &[2, 3]);
	}
}
