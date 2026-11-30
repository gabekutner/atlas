use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::thread;

use crate::cells::flow::{Local, imbalance};
use crate::cells::network::{Adjacent, Network};
use crate::shared::cores;

const NONE: u32 = u32::MAX;
const DIRECTIONS: [(f64, f64); 4] = [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, -1.0)];
const CUT_TOGETHER: usize = 100_000;
const CUT_ALONE: usize = 4_000_000;

pub struct Cells {
	pub smallest: Vec<u32>,
	pub parents: Vec<Vec<u32>>,
	pub counts: Vec<u32>,
}

pub fn partition(network: &Network, levels: &[usize]) -> Cells {
	let size = network.junctions.len();
	let adjacent = Adjacent::nodes(size, &network.edges);
	let marks: Vec<AtomicU64> = (0..size).map(|_| AtomicU64::new(0)).collect();
	let tags = AtomicU32::new(1);
	let cutter = Cutter { network, adjacent: &adjacent, marks: &marks, tags: &tags };

	let connected: Vec<u32> = (0..size as u32).filter(|&n| !adjacent.of(n).is_empty()).collect();
	let top = cutter.split(connected, levels[levels.len() - 1]);
	let insides = cutter.insides(&top, levels);

	let (smallest, counts) = (vec![NONE; size], vec![0; levels.len()]);
	let mut cells = Cells { smallest, parents: Vec::new(), counts };
	for (biggest, inside) in insides.into_iter().enumerate() {
		cells.join(biggest as u32, inside);
	}

	cells
}

struct Inside {
	smallest: Vec<(u32, u32)>,
	parents: Vec<Vec<u32>>,
	counts: Vec<u32>,
}

impl Cells {
	fn join(&mut self, biggest: u32, inside: Inside) {
		let top = self.counts.len();
		let before = self.counts.clone();

		for (node, cell) in inside.smallest {
			self.smallest[node as usize] = cell + before[0];
		}

		for path in inside.parents {
			let mut lifted: Vec<u32> =
				path.iter().enumerate().map(|(i, &cell)| cell + before[i + 1]).collect();
			if top > 1 {
				lifted.push(biggest);
			}

			self.parents.push(lifted);
		}

		for level in 0..top - 1 {
			self.counts[level] += inside.counts[level];
		}

		self.counts[top - 1] += 1;
	}
}

impl Cells {
	pub fn at(&self, node: u32, level: usize) -> u32 {
		let smallest = self.smallest[node as usize];
		if level == 1 || smallest == NONE {
			return smallest;
		}

		self.parents[smallest as usize][level - 2]
	}

	pub fn crossings(&self, network: &Network) -> Vec<u64> {
		let mut crossing = vec![0u64; self.counts.len()];

		for &(a, b) in &network.edges {
			let (a, b) = (self.smallest[a as usize], self.smallest[b as usize]);
			if a == b {
				continue;
			}

			crossing[0] += 1;
			for (level, (x, y)) in
				self.parents[a as usize].iter().zip(&self.parents[b as usize]).enumerate()
			{
				if x != y {
					crossing[level + 1] += 1;
				}
			}
		}

		crossing
	}
}

struct Cutter<'a> {
	network: &'a Network,
	adjacent: &'a Adjacent,
	marks: &'a [AtomicU64],
	tags: &'a AtomicU32,
}

impl Cutter<'_> {
	fn insides(&self, biggest: &[Vec<u32>], levels: &[usize]) -> Vec<Inside> {
		cores::each(biggest.len(), |at| self.inside(biggest[at].clone(), levels))
	}

	fn inside(&self, nodes: Vec<u32>, levels: &[usize]) -> Inside {
		let top = levels.len();
		let mut inside = Inside { smallest: Vec::new(), parents: Vec::new(), counts: vec![0; top] };
		let mut work = vec![(nodes, top, Vec::new())];

		while let Some((nodes, level, mut path)) = work.pop() {
			let id = if level < top { inside.counts[level - 1] } else { 0 };
			if level < top {
				inside.counts[level - 1] += 1;
			}

			if level == 1 {
				inside.smallest.extend(nodes.into_iter().map(|node| (node, id)));
				inside.parents.push(path.iter().rev().copied().collect());
				continue;
			}

			if level < top {
				path.push(id);
			}

			for piece in self.split(nodes, levels[level - 2]).into_iter().rev() {
				work.push((piece, level - 1, path.clone()));
			}
		}

		inside
	}

	fn split(&self, nodes: Vec<u32>, largest: usize) -> Vec<Vec<u32>> {
		let (mut done, mut pending) = (Vec::new(), vec![nodes]);

		while let Some(piece) = pending.pop() {
			if piece.len() <= largest {
				done.push(piece);
				continue;
			}

			let (one, other) = self.bisect(piece);
			pending.push(one);
			pending.push(other);
		}

		done
	}

	fn bisect(&self, nodes: Vec<u32>) -> (Vec<u32>, Vec<u32>) {
		let local = self.localize(nodes);
		let squeeze = self.squeeze(&local.nodes);

		let size = local.nodes.len();
		let cuts = if !(CUT_TOGETHER..CUT_ALONE).contains(&size) {
			DIRECTIONS.map(|direction| self.cut_across(&local, direction, squeeze)).to_vec()
		} else {
			self.cut_together(&local, squeeze)
		};

		let mut best: Option<(u32, usize, Vec<bool>)> = None;
		for (cut, side) in cuts {
			let smaller = side.len() / 2 - imbalance(&side);
			if best.as_ref().is_none_or(|(c, s, _)| cut < *c || (cut == *c && smaller > *s)) {
				best = Some((cut, smaller, side));
			}
		}

		let (_, _, side) = best.unwrap();
		let (mut one, mut other) = (Vec::new(), Vec::new());
		for (i, &n) in local.nodes.iter().enumerate() {
			if side[i] { one.push(n) } else { other.push(n) }
		}

		(one, other)
	}

	fn cut_across(&self, local: &Local, direction: (f64, f64), squeeze: f64) -> (u32, Vec<bool>) {
		local.cut(&self.ordered(local, direction, squeeze))
	}

	fn cut_together(&self, local: &Local, squeeze: f64) -> Vec<(u32, Vec<bool>)> {
		thread::scope(|scope| {
			let tried = DIRECTIONS
				.map(|direction| scope.spawn(move || self.cut_across(local, direction, squeeze)));

			tried.into_iter().map(|cut| cut.join().unwrap()).collect()
		})
	}

	fn localize(&self, nodes: Vec<u32>) -> Local {
		let tag = self.tags.fetch_add(1, Ordering::Relaxed) as u64;
		for (i, &n) in nodes.iter().enumerate() {
			self.marks[n as usize].store(tag << 32 | i as u64, Ordering::Relaxed);
		}

		let mut starts = vec![0u32; nodes.len() + 1];
		for (u, &n) in nodes.iter().enumerate() {
			for &m in self.adjacent.of(n) {
				let v = self.local(m, tag);
				if v != NONE && v as usize > u {
					starts[u + 1] += 1;
					starts[v as usize + 1] += 1;
				}
			}
		}

		for i in 0..nodes.len() {
			starts[i + 1] += starts[i];
		}

		let arcs = starts[nodes.len()] as usize;
		let (mut next, mut targets, mut reverse) =
			(starts.clone(), vec![0u32; arcs], vec![0u32; arcs]);
		for (u, &n) in nodes.iter().enumerate() {
			for &m in self.adjacent.of(n) {
				let v = self.local(m, tag);
				if v == NONE || v as usize <= u {
					continue;
				}

				let (a, b) = (next[u], next[v as usize]);
				(targets[a as usize], targets[b as usize]) = (v, u as u32);
				(reverse[a as usize], reverse[b as usize]) = (b, a);
				next[u] += 1;
				next[v as usize] += 1;
			}
		}

		Local { nodes, starts, targets, reverse }
	}

	fn local(&self, node: u32, tag: u64) -> u32 {
		let mark = self.marks[node as usize].load(Ordering::Relaxed);

		if mark >> 32 == tag { mark as u32 } else { NONE }
	}

	fn squeeze(&self, nodes: &[u32]) -> f64 {
		let latitudes: f64 =
			nodes.iter().map(|&n| self.network.junctions[n as usize].0 as f64).sum();

		(latitudes / nodes.len() as f64 / 1e7).to_radians().cos()
	}

	fn ordered(&self, local: &Local, (north, east): (f64, f64), squeeze: f64) -> Vec<u32> {
		let along: Vec<f64> = local
			.nodes
			.iter()
			.map(|&n| self.network.junctions[n as usize])
			.map(|(latitude, longitude)| {
				north * latitude as f64 + east * longitude as f64 * squeeze
			})
			.collect();
		let mut order: Vec<u32> = (0..local.nodes.len() as u32).collect();
		order.sort_by(|&a, &b| along[a as usize].total_cmp(&along[b as usize]));

		order
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::cells::network::Road;
	use crate::cells::network::tests::{grid, joined};

	#[test]
	fn a_grid_is_cut_straight_across() {
		let roads = grid(20, 20);
		let cells = partition(&roads, &[300]);

		assert_eq!(cells.counts, vec![2]);
		assert_eq!(cells.crossings(&roads), vec![20]);
	}

	#[test]
	fn two_towns_are_cut_at_the_road_between_them() {
		let mut roads = grid(10, 30);
		let crossing: Vec<(u32, u32)> = (0..10).map(|r| (r * 30 + 14, r * 30 + 15)).collect();
		let kept: Vec<bool> = roads.edges.iter().map(|edge| !crossing.contains(edge)).collect();
		roads.roads = roads.roads.iter().zip(&kept).filter(|(_, k)| **k).map(|(r, _)| *r).collect();
		roads.edges.retain(|edge| !crossing.contains(edge));

		let (from, to) = joined(30, 5, 14, 15);
		roads.add(from, to, Road::street(0, 64));
		let cells = partition(&roads, &[150]);

		assert_eq!(cells.counts, vec![2]);
		assert_eq!(cells.crossings(&roads), vec![1]);
	}

	#[test]
	fn every_cell_fits_its_level_and_sits_inside_one_bigger_cell() {
		let roads = grid(40, 40);
		let cells = partition(&roads, &[30, 200, 900]);
		let mut sizes = vec![0usize; cells.counts[0] as usize];

		for &cell in &cells.smallest {
			sizes[cell as usize] += 1;
		}

		assert!(sizes.iter().all(|&s| s > 0 && s <= 30));
		assert!(cells.parents.iter().all(|p| p.len() == 2));
		assert!(cells.counts[2] >= 2 && cells.counts[1] >= 8);

		let crossings = cells.crossings(&roads);
		assert!(crossings[0] >= crossings[1] && crossings[1] >= crossings[2] && crossings[2] >= 40);
	}
}
