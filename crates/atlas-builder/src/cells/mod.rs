mod costs;
mod crossings;
mod file;
mod flow;
pub mod network;
mod split;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Instant;

use crate::Result;
use crate::cells::network::Network;
use crate::roads::Roads;
use crate::roads::turns::Turn;
use crate::shared::memory;

const FOLDER: &str = "cells";

const LEVELS: [usize; 4] = [128, 4096, 65_536, 2_097_152];

pub fn build(out: &Path, build: u64, roads: &Roads) -> Result<()> {
	let network = &roads.network;
	let started = Instant::now();
	let cells = split::partition(network, &LEVELS);
	let crossing = cells.crossings(network);
	println!("cells, from {} car roads, in {:.1?}:", network.edges.len(), started.elapsed());

	for (level, (count, crossing)) in cells.counts.iter().zip(&crossing).enumerate() {
		println!("  level {}: {count} cells, {crossing} roads crossing between them", level + 1);
	}

	memory::report("splitting into cells");

	let started = Instant::now();
	let bans = car_bans(&roads.banned, network);
	let tiles = (roads.tile_size, &roads.per_tile);
	let written = file::write(&out.join(FOLDER), build, network, &cells, &bans, tiles)?;
	let (pairs, files) = (written.pairs, written.files);
	println!("crossing times: {pairs} pairs in {files} files, in {:.1?}", started.elapsed());
	memory::report("timing crossings");

	Ok(())
}

fn car_bans(banned: &[Turn], network: &Network) -> HashSet<(u32, u32)> {
	let mut numbers: HashMap<(u32, u32), u32> = HashMap::new();
	for turn in banned {
		numbers.insert((turn.from.tile, turn.from.index), u32::MAX);
		numbers.insert((turn.to.tile, turn.to.index), u32::MAX);
	}

	for (number, road) in network.roads.iter().enumerate() {
		if let Some(found) = numbers.get_mut(&(road.tile, road.index)) {
			*found = number as u32;
		}
	}

	let mut bans = HashSet::new();
	for turn in banned {
		let from = numbers[&(turn.from.tile, turn.from.index)];
		let to = numbers[&(turn.to.tile, turn.to.index)];
		if from != u32::MAX && to != u32::MAX {
			bans.insert((from, to));
		}
	}

	bans
}
