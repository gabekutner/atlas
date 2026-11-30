use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::Path;

use crate::Result;
use crate::cells::costs::{self, Cost};
use crate::cells::crossings::{Clique, Graph, Leg, Through, is_backward, road_of};
use crate::cells::network::{Adjacent, Network};
use crate::cells::split::Cells;
use crate::shared::{cores, manifest};

const LEVELS_NAME: &str = "levels";

const MAGIC: &[u8; 4] = b"RBCL";
const VERSION: u16 = 3;
const BACKWARD_BIT: u32 = 1 << 31;

pub struct Written {
	pub cliques: Vec<usize>,
	pub pairs: u64,
	pub files: usize,
}

pub fn write(
	dir: &Path,
	build: u64,
	network: &Network,
	cells: &Cells,
	bans: &HashSet<(u32, u32)>,
	tiles: (u32, &BTreeMap<u32, u32>),
) -> Result<Written> {
	fs::create_dir_all(dir)?;
	write_junctions(dir, build, cells, tiles)?;
	let roads = Adjacent::roads(network.junctions.len(), &network.edges);
	let graph = Graph { network, cells, roads, bans };
	let top = cells.counts.len();
	let members = members(network, cells, top);

	let writer = Writer { dir, build, graph: &graph, members: &members, top };
	let mut written = Written { cliques: vec![0; top], pairs: 0, files: 0 };
	let mut groups = HashMap::new();

	let below = cells.counts[top.saturating_sub(2)] as usize;
	for done in cores::each(below, |group| writer.group(group as u32)) {
		let (cliques, counted) = done?;
		written.add(&counted);
		groups.extend(cliques);
	}

	let tops = if top >= 2 { cells.counts[top - 1] as usize } else { 0 };
	for done in cores::each(tops, |cell| writer.top(cell as u32, &groups)) {
		written.add(&done?);
	}

	fs::write(dir.join(LEVELS_NAME), members.encode(build, cells))?;

	Ok(written)
}

fn write_junctions(
	dir: &Path,
	build: u64,
	cells: &Cells,
	(size, counts): (u32, &BTreeMap<u32, u32>),
) -> Result<()> {
	let (mut first, mut written) = (0usize, Vec::new());

	for (&tile, &count) in counts {
		let mut out = header(build);
		out.extend(tile.to_le_bytes());
		out.extend(count.to_le_bytes());

		for &cell in &cells.smallest[first..first + count as usize] {
			out.extend(cell.to_le_bytes());
		}

		fs::write(dir.join(format!("{tile}.tile")), out)?;
		written.push(tile);
		first += count as usize;
	}

	Ok(fs::write(dir.join(manifest::NAME), manifest::encode(build, size, 1, &written))?)
}

struct Writer<'a> {
	dir: &'a Path,
	build: u64,
	graph: &'a Graph<'a>,
	members: &'a Members,
	top: usize,
}

impl Writer<'_> {
	fn group(&self, group: u32) -> io::Result<(HashMap<u32, Clique>, Written)> {
		let below = if self.top >= 2 { self.top - 1 } else { self.top };
		let mut counted = Written { cliques: vec![0; self.top], pairs: 0, files: 1 };
		let (mut cliques, mut out) = (HashMap::new(), header(self.build));

		for level in 1..=below {
			let mut made = HashMap::new();
			for cell in self.members.cells(level, below, group) {
				let nodes = self.members.nodes(level, cell);
				let through = if level == 1 { Through::Roads } else { Through::Cells(&cliques) };
				let clique = self.graph.clique(&nodes, level, cell, &through);
				encode_clique(&clique, self.graph, level, cell, &mut out);
				counted.cliques[level - 1] += 1;
				counted.pairs += clique.costs.len() as u64;
				made.insert(cell, clique);
			}

			cliques = made;
		}

		fs::write(self.dir.join(format!("group-{group}")), out)?;

		Ok((cliques, counted))
	}

	fn top(&self, cell: u32, groups: &HashMap<u32, Clique>) -> io::Result<Written> {
		let nodes = self.members.nodes(self.top, cell);
		let clique = self.graph.clique(&nodes, self.top, cell, &Through::Cells(groups));
		let mut out = header(self.build);
		encode_clique(&clique, self.graph, self.top, cell, &mut out);
		fs::write(self.dir.join(format!("top-{cell}")), out)?;

		let mut counted =
			Written { cliques: vec![0; self.top], pairs: clique.costs.len() as u64, files: 1 };
		counted.cliques[self.top - 1] = 1;

		Ok(counted)
	}
}

impl Written {
	fn add(&mut self, other: &Written) {
		for (mine, theirs) in self.cliques.iter_mut().zip(&other.cliques) {
			*mine += theirs;
		}

		self.pairs += other.pairs;
		self.files += other.files;
	}
}

fn header(build: u64) -> Vec<u8> {
	let mut out = MAGIC.to_vec();
	out.extend(VERSION.to_le_bytes());
	out.extend(build.to_le_bytes());

	out
}

struct Members {
	starts: Vec<u32>,
	nodes: Vec<u32>,
	firsts: Vec<Vec<u32>>,
}

fn members(network: &Network, cells: &Cells, top: usize) -> Members {
	let smallest = cells.counts[0] as usize;
	let mut starts = vec![0u32; smallest + 1];

	for &cell in &cells.smallest {
		if (cell as usize) < smallest {
			starts[cell as usize + 1] += 1;
		}
	}

	for i in 0..smallest {
		starts[i + 1] += starts[i];
	}

	let mut next = starts.clone();
	let mut nodes = vec![0u32; starts[smallest] as usize];
	for node in 0..network.junctions.len() as u32 {
		let cell = cells.smallest[node as usize];
		if (cell as usize) < smallest {
			nodes[next[cell as usize] as usize] = node;
			next[cell as usize] += 1;
		}
	}

	let mut firsts = vec![(0..smallest as u32).collect::<Vec<u32>>()];
	for level in 2..=top {
		let mut first = vec![0u32; cells.counts[level - 1] as usize];
		for cell in (0..smallest).rev() {
			first[cells.parents[cell][level - 2] as usize] = cell as u32;
		}

		firsts.push(first);
	}

	Members { starts, nodes, firsts }
}

impl Members {
	fn run(&self, level: usize, cell: u32) -> std::ops::Range<u32> {
		let first = &self.firsts[level - 1];
		let end = first.get(cell as usize + 1).copied().unwrap_or(self.starts.len() as u32 - 1);

		first[cell as usize]..end
	}

	fn cells(&self, level: usize, within: usize, cell: u32) -> std::ops::Range<u32> {
		let run = self.run(within, cell);
		let first = &self.firsts[level - 1];
		let start = first.partition_point(|&f| f < run.start) as u32;
		let end = first.partition_point(|&f| f < run.end) as u32;

		start..end
	}

	fn nodes(&self, level: usize, cell: u32) -> Vec<u32> {
		let run = self.run(level, cell);
		let (start, end) = (self.starts[run.start as usize], self.starts[run.end as usize]);

		self.nodes[start as usize..end as usize].to_vec()
	}

	fn encode(&self, build: u64, cells: &Cells) -> Vec<u8> {
		let mut out = header(build);
		out.extend((cells.counts.len() as u32).to_le_bytes());
		out.extend(cells.counts[0].to_le_bytes());

		for first in &self.firsts[1..] {
			out.extend((first.len() as u32).to_le_bytes());
			for cell in first {
				out.extend(cell.to_le_bytes());
			}
		}

		let cases = costs::cases();
		out.extend((cases.len() as u32).to_le_bytes());
		for ratio in cases.iter().flatten() {
			out.extend((*ratio as f32).to_le_bytes());
		}

		out
	}
}

fn encode_clique(clique: &Clique, graph: &Graph, level: usize, cell: u32, out: &mut Vec<u8>) {
	for part in [level as u32, cell, clique.entries.len() as u32, clique.exits.len() as u32] {
		out.extend(part.to_le_bytes());
	}

	for &leg in &clique.entries {
		encode_leg(graph, leg, graph.leaves(leg), out);
	}

	for &leg in &clique.exits {
		encode_leg(graph, leg, graph.arrives(leg), out);
	}

	let mut data = Vec::new();
	let mut offsets = Vec::with_capacity(clique.costs.len() + 1);
	for choices in &clique.costs {
		offsets.push(data.len() as u32);
		for choice in choices {
			data.push(choice.case);
			encode_cost(&choice.cost, &mut data);
		}
	}

	offsets.push(data.len() as u32);
	for offset in offsets {
		out.extend(offset.to_le_bytes());
	}

	out.extend(data);
}

fn encode_leg(graph: &Graph, leg: Leg, far: u32, out: &mut Vec<u8>) {
	let road = &graph.network.roads[road_of(leg)];
	let index = road.index | if is_backward(leg) { BACKWARD_BIT } else { 0 };
	out.extend(road.tile.to_le_bytes());
	out.extend(index.to_le_bytes());
	out.extend(graph.cells.smallest[far as usize].to_le_bytes());
}

fn encode_cost(cost: &Cost, out: &mut Vec<u8>) {
	let kinds: Vec<(usize, f32)> =
		cost.seconds.iter().copied().enumerate().filter(|(_, s)| *s > 0.0).collect();
	out.extend(cost.wait.to_le_bytes());
	out.push(kinds.len() as u8);

	for (class, seconds) in kinds {
		out.push(class as u8);
		out.extend(seconds.to_le_bytes());
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::cells::costs::CLASSES;
	use crate::cells::network::tests::grid;
	use crate::cells::split::partition;

	fn fastest(clique: &Clique, pair: usize) -> Option<f64> {
		costs::quickest(&clique.costs[pair], &[1.0; CLASSES]).map(|(_, seconds)| seconds)
	}

	#[test]
	fn crossing_times_built_from_smaller_cells_match_searching_every_road() {
		let (network, bans) = (grid(24, 24), HashSet::new());
		let cells = partition(&network, &[40, 200]);
		let roads = Adjacent::roads(network.junctions.len(), &network.edges);
		let graph = Graph { network: &network, cells: &cells, roads, bans: &bans };
		let members = members(&network, &cells, 2);

		for cell in 0..cells.counts[1] {
			let mut below = HashMap::new();
			for small in members.cells(1, 2, cell) {
				let clique = graph.clique(&members.nodes(1, small), 1, small, &Through::Roads);
				below.insert(small, clique);
			}

			let nodes = members.nodes(2, cell);
			let layered = graph.clique(&nodes, 2, cell, &Through::Cells(&below));
			let flat = graph.clique(&nodes, 2, cell, &Through::Roads);

			assert_eq!(layered.entries, flat.entries);
			assert!(!flat.costs.is_empty());
			for pair in 0..flat.costs.len() {
				let (one, other) = (fastest(&layered, pair), fastest(&flat, pair));
				assert!(
					one.zip(other).is_none_or(|(a, b)| (a - b).abs() < 0.01),
					"{one:?} against {other:?}"
				);
				assert_eq!(one.is_some(), other.is_some());
			}
		}
	}

	#[test]
	fn a_cost_lists_only_the_kinds_of_road_driven() {
		let mut cost = Cost::waiting(15.0);
		cost.seconds[6] = 12.0;
		let mut out = Vec::new();
		encode_cost(&cost, &mut out);

		assert_eq!(&out[0..4], &15.0f32.to_le_bytes());
		assert_eq!(out[4], 1);
		assert_eq!(out[5], 6);
		assert_eq!(&out[6..10], &12.0f32.to_le_bytes());
	}
}
