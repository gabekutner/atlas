use std::collections::BTreeMap;
use std::path::Path;

use osmpbf::{DenseNode, Node, PrimitiveBlock};

use crate::read::controls::{self, GIVE_WAY, SIGNAL, STOP};
use crate::read::points::{Point, PointWriter};
use crate::read::{Pass, Tags, scan};
use crate::roads::tile;
use crate::shared::grid::Grid;
use crate::shared::sort::Sorted;
use crate::shared::spool::{Spool, Spooled};
use crate::{Result, SORT_LIMIT};

#[derive(Default)]
pub struct Counts {
	pub found: u64,
	pub missing: u64,
	pub junctions: u64,
	pub signals: u64,
	pub stops: u64,
	pub gives: u64,
	pub per_tile: BTreeMap<u32, u32>,
}

pub struct Found {
	pub counts: Counts,
	pub junctions: Spooled,
}

struct Joiner {
	wanted: Sorted,
	next: Option<(u64, u64)>,
	previous: i64,
	points: PointWriter,
	junctions: Spool,
	grid: Grid,
	counts: Counts,
}

#[derive(Clone, Copy)]
struct Spot {
	id: i64,
	latitude: i32,
	longitude: i32,
	control: u8,
}

pub fn read(extract: &str, mut wanted: Sorted, work: &Path, grid: Grid) -> Result<Found> {
	let points = PointWriter::create(&work.join("points"))?;
	let junctions = Spool::create(work, "junctions", SORT_LIMIT)?;
	let (next, counts) = (wanted.next()?, Counts::default());
	let mut joiner = Joiner { wanted, next, previous: i64::MIN, points, junctions, grid, counts };
	scan(extract, &mut joiner)?;

	joiner.finish()
}

impl Pass for Joiner {
	fn block(&mut self, block: &PrimitiveBlock) -> Result<()> {
		for group in block.groups() {
			for node in group.nodes() {
				self.node(Spot::plain(&node))?;
			}

			for node in group.dense_nodes() {
				self.node(Spot::dense(&node))?;
			}
		}

		Ok(())
	}
}

impl Spot {
	fn plain(node: &Node) -> Spot {
		let control = controls::tagged(&Tags::new(node.tags().collect()));

		Spot {
			id: node.id(),
			latitude: node.decimicro_lat(),
			longitude: node.decimicro_lon(),
			control,
		}
	}

	fn dense(node: &DenseNode) -> Spot {
		let control = controls::tagged(&Tags::new(node.tags().collect()));

		Spot {
			id: node.id(),
			latitude: node.decimicro_lat(),
			longitude: node.decimicro_lon(),
			control,
		}
	}
}

impl Joiner {
	fn node(&mut self, spot: Spot) -> Result<()> {
		if spot.id <= self.previous {
			let (id, previous) = (spot.id, self.previous);
			return Err(format!("points are not sorted by id: {id} after {previous}").into());
		}

		self.previous = spot.id;
		let id = spot.id as u64;

		while let Some((wanted, uses)) = self.next {
			if wanted > id {
				break;
			}

			if wanted == id {
				self.found(spot, uses > 1)?;
			} else {
				self.counts.missing += 1;
			}

			self.next = self.wanted.next()?;
		}

		Ok(())
	}

	fn found(&mut self, spot: Spot, junction: bool) -> Result<()> {
		let mut point = Point::plain(spot.latitude, spot.longitude);
		point.control = spot.control;

		if junction {
			point.index = self.number(spot)?;
		}

		let kind = controls::kind_of(spot.control);
		self.counts.found += 1;
		self.counts.signals += (kind == SIGNAL) as u64;
		self.counts.stops += (kind == STOP) as u64;
		self.counts.gives += (kind == GIVE_WAY) as u64;

		Ok(self.points.add(spot.id as u64, point)?)
	}

	fn number(&mut self, spot: Spot) -> Result<u32> {
		let tile = self.grid.tile(spot.latitude, spot.longitude);
		let next = self.counts.per_tile.entry(tile).or_insert(0);
		let index = *next;
		*next += 1;

		self.counts.junctions += 1;
		self.junctions.add(tile, &tile::encode_point(spot.latitude, spot.longitude))?;

		Ok(index)
	}

	fn finish(mut self) -> Result<Found> {
		while self.next.is_some() {
			self.counts.missing += 1;
			self.next = self.wanted.next()?;
		}

		self.points.finish()?;

		Ok(Found { counts: self.counts, junctions: self.junctions.finish()? })
	}
}
