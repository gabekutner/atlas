use std::path::Path;

use osmpbf::PrimitiveBlock;

use crate::Result;
use crate::places::details;
use crate::places::file::Places;
use crate::read::points::{Point, PointWriter};
use crate::read::{Pass, Tags, scan};
use crate::shared::sort::Sorted;

struct Nodes<'a> {
	wanted: Sorted,
	next: Option<u64>,
	previous: i64,
	table: PointWriter,
	places: &'a mut Places,
}

pub fn read(extract: &str, wanted: Sorted, table: &Path, places: &mut Places) -> Result<()> {
	let table = PointWriter::create(table)?;
	let mut nodes = Nodes { wanted, next: None, previous: i64::MIN, table, places };
	nodes.advance()?;
	scan(extract, &mut nodes)?;

	Ok(nodes.table.finish()?)
}

impl Pass for Nodes<'_> {
	fn block(&mut self, block: &PrimitiveBlock) -> Result<()> {
		for group in block.groups() {
			for node in group.nodes() {
				let tags = Tags::new(node.tags().collect());
				self.node(node.id(), node.decimicro_lat(), node.decimicro_lon(), &tags)?;
			}

			for node in group.dense_nodes() {
				let tags = Tags::new(node.tags().collect());
				self.node(node.id(), node.decimicro_lat(), node.decimicro_lon(), &tags)?;
			}
		}

		Ok(())
	}
}

impl Nodes<'_> {
	fn node(&mut self, id: i64, latitude: i32, longitude: i32, tags: &Tags) -> Result<()> {
		if id <= self.previous {
			let previous = self.previous;
			return Err(format!("points are not sorted by id: {id} after {previous}").into());
		}

		self.previous = id;
		while let Some(wanted) = self.next {
			if wanted > id as u64 {
				break;
			}

			if wanted == id as u64 {
				self.table.add(wanted, Point::plain(latitude, longitude))?;
			}

			self.advance()?;
		}

		if let Some(details) = details::read(tags) {
			self.places.add(details.at(latitude, longitude))?;
		}

		Ok(())
	}

	fn advance(&mut self) -> Result<()> {
		self.next = self.wanted.next()?.map(|(id, _)| id);

		Ok(())
	}
}
