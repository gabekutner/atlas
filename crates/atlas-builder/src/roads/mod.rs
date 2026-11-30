mod bins;
mod cut;
mod headings;
mod islands;
mod junctions;
pub mod tile;
pub mod turns;
mod wanted;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use osmpbf::Way;

use crate::cells::network::Network;
use crate::read::Tags;
use crate::read::rules::{self, Road};
use crate::roads::islands::Sizes;
use crate::roads::tile::TileBuilder;
use crate::roads::turns::Turn;
use crate::shared::grid::Grid;
use crate::shared::spool::{Spool, Spooled};
use crate::shared::{manifest, memory};
use crate::{Result, SORT_LIMIT};

const TILE_SIZE: i64 = 2_500_000;

pub struct Roads {
	pub network: Network,
	pub banned: Vec<Turn>,
	pub per_tile: BTreeMap<u32, u32>,
	pub tile_size: u32,
}

struct Parts {
	junctions: Spooled,
	segments: Spooled,
	bins: Spooled,
	links: Spooled,
	turns: Spooled,
}

pub fn build(extract: &str, out: &Path, work: &Path, build: u64) -> Result<Roads> {
	let grid = Grid::new(TILE_SIZE).ok_or("tile size does not divide the globe evenly")?;

	let wanted = wanted::read(extract, work)?;
	println!("roads kept:     {}", wanted.roads);
	memory::report("reading roads");

	let found = junctions::read(extract, wanted.points.finish()?, work, grid)?;
	let counts = &found.counts;
	println!("points found:   {}", counts.found);
	println!("points missing: {}", counts.missing);
	println!("intersections:  {}", counts.junctions);
	println!("traffic lights: {}", counts.signals);
	println!("stop signs:     {}", counts.stops);
	println!("give way signs: {}", counts.gives);
	memory::report("reading points");

	let cut = cut::run(extract, work, grid, &wanted.restrictions, &counts.per_tile)?;
	println!("segments:       {}", cut.count);
	memory::report("cutting segments");

	let banned = turns::banned(&wanted.restrictions, &cut.meetings);
	let mut turns = Spool::create(work, "turns", SORT_LIMIT)?;
	for turn in &banned {
		turns.add(turn.junction.tile, &turn.bytes())?;
	}
	let restrictions = wanted.restrictions.all().len();
	println!("restrictions:   {restrictions}, banning {} turns", banned.len());

	let (junctions, segments, bins, links) = (found.junctions, cut.segments, cut.bins, cut.links);
	let parts = Parts { junctions, segments, bins, links, turns: turns.finish()? };
	let written = write(out, grid, parts, build, &cut.islands)?;
	println!("tiles written:  {written}, as build {build:016x}");
	memory::report("writing tiles");

	let (network, per_tile, tile_size) = (cut.network, found.counts.per_tile, grid.size());

	Ok(Roads { network, banned, per_tile, tile_size })
}

fn road_of(way: &Way) -> Option<Road> {
	rules::interpret(&Tags::new(way.tags().collect()))
}

fn write(out: &Path, grid: Grid, mut parts: Parts, build: u64, islands: &Sizes) -> Result<usize> {
	fs::create_dir_all(out)?;
	let mut builder = TileBuilder::default();
	let mut written = Vec::new();

	while let Some(tile) = parts.next_tile() {
		while parts.junctions.tile() == Some(tile) {
			builder.junction(parts.junctions.take()?);
		}

		while parts.segments.tile() == Some(tile) {
			builder.segment(&islands.mark(tile, parts.segments.take()?));
		}

		while parts.bins.tile() == Some(tile) {
			builder.bin(parts.bins.take()?);
		}

		while parts.links.tile() == Some(tile) {
			builder.link(parts.links.take()?);
		}

		while parts.turns.tile() == Some(tile) {
			builder.turn(parts.turns.take()?);
		}

		let (junctions, segments) = (builder.junction_count(), builder.segment_count());
		let bytes = builder.finish(tile, grid.size(), bins::PER_SIDE as u16);
		fs::write(out.join(format!("{tile}.tile")), &bytes)?;
		written.push(tile);

		let (latitude, longitude) = grid.corner(tile);
		println!("  {tile}.tile at {latitude},{longitude}: {} bytes", bytes.len());
		println!("    {junctions} intersections, {segments} segments");
	}

	let listing = manifest::encode(build, grid.size(), bins::PER_SIDE as u16, &written);
	fs::write(out.join(manifest::NAME), listing)?;

	Ok(written.len())
}

impl Parts {
	fn next_tile(&self) -> Option<u32> {
		let (junctions, segments) = (self.junctions.tile(), self.segments.tile());
		let (bins, links, turns) = (self.bins.tile(), self.links.tile(), self.turns.tile());

		[junctions, segments, bins, links, turns].into_iter().flatten().min()
	}
}
