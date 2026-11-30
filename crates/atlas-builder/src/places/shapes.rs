use std::path::Path;

use osmpbf::{PrimitiveBlock, RelMember, RelMemberType, Relation, Way};

use crate::places::details::{self, Details};
use crate::places::file::Places;
use crate::read::points::{Point, PointTable};
use crate::read::{Pass, Tags, scan};
use crate::shared::sort::{Sorted, Sorter};
use crate::{Result, SORT_LIMIT};

#[derive(Default)]
pub struct Areas {
	pub details: Vec<Details>,
	pub outers: Vec<Vec<i64>>,
}

struct Wanted<'a> {
	outers: &'a [i64],
	points: Sorter,
}

struct Ways<'a> {
	table: PointTable,
	outers: &'a [i64],
	sums: Vec<Sum>,
	places: &'a mut Places,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sum {
	latitude: i64,
	longitude: i64,
	count: i64,
}

pub fn areas(extract: &str) -> Result<Areas> {
	let mut areas = Areas::default();
	scan(extract, &mut areas)?;

	Ok(areas)
}

pub fn wanted(extract: &str, outers: &[i64], work: &Path) -> Result<Sorted> {
	let points = Sorter::new(work, "place-points-wanted", SORT_LIMIT);
	let mut wanted = Wanted { outers, points };
	scan(extract, &mut wanted)?;

	Ok(wanted.points.finish()?)
}

pub fn middles(
	extract: &str,
	table: &Path,
	areas: Areas,
	outers: &[i64],
	places: &mut Places,
) -> Result<()> {
	let (table, sums) = (PointTable::open(table)?, vec![Sum::default(); outers.len()]);
	let mut ways = Ways { table, outers, sums, places };
	scan(extract, &mut ways)?;

	for (details, outers) in areas.details.into_iter().zip(&areas.outers) {
		if let Some((latitude, longitude)) = ways.around(outers).middle() {
			ways.places.add(details.at(latitude, longitude))?;
		}
	}

	Ok(())
}

impl Pass for Areas {
	fn block(&mut self, block: &PrimitiveBlock) -> Result<()> {
		for group in block.groups() {
			for relation in group.relations() {
				self.relation(&relation);
			}
		}

		Ok(())
	}
}

impl Areas {
	fn relation(&mut self, relation: &Relation) {
		let tags = Tags::new(relation.tags().collect());
		if tags.get("type") != "multipolygon" {
			return;
		}

		let Some(details) = details::read(&tags) else {
			return;
		};

		let outers: Vec<i64> = relation.members().filter(is_outer).map(|m| m.member_id).collect();
		if !outers.is_empty() {
			self.details.push(details);
			self.outers.push(outers);
		}
	}
}

fn is_outer(member: &RelMember) -> bool {
	member.member_type == RelMemberType::Way && matches!(member.role().unwrap_or(""), "outer" | "")
}

impl Pass for Wanted<'_> {
	fn block(&mut self, block: &PrimitiveBlock) -> Result<()> {
		for group in block.groups() {
			for way in group.ways() {
				self.way(&way)?;
			}
		}

		Ok(())
	}
}

impl Wanted<'_> {
	fn way(&mut self, way: &Way) -> Result<()> {
		let outer = self.outers.binary_search(&way.id()).is_ok();
		if !outer && details::read(&Tags::new(way.tags().collect())).is_none() {
			return Ok(());
		}

		for id in way.refs() {
			self.points.add(id as u64)?;
		}

		Ok(())
	}
}

impl Pass for Ways<'_> {
	fn block(&mut self, block: &PrimitiveBlock) -> Result<()> {
		for group in block.groups() {
			for way in group.ways() {
				self.way(&way)?;
			}
		}

		Ok(())
	}
}

impl Ways<'_> {
	fn way(&mut self, way: &Way) -> Result<()> {
		let details = details::read(&Tags::new(way.tags().collect()));
		let outer = self.outers.binary_search(&way.id()).ok();
		if details.is_none() && outer.is_none() {
			return Ok(());
		}

		let refs: Vec<i64> = way.refs().collect();
		let sum = corners(&self.table, &refs);

		if let Some(i) = outer {
			self.sums[i] = sum;
		}

		if let (Some(details), Some((latitude, longitude))) = (details, sum.middle()) {
			self.places.add(details.at(latitude, longitude))?;
		}

		Ok(())
	}

	fn around(&self, outers: &[i64]) -> Sum {
		let found = outers.iter().filter_map(|id| self.outers.binary_search(id).ok());

		found.fold(Sum::default(), |total, i| total.with(self.sums[i]))
	}
}

fn corners(table: &PointTable, refs: &[i64]) -> Sum {
	let closed = refs.len() > 1 && refs.first() == refs.last();
	let corners = if closed { &refs[..refs.len() - 1] } else { refs };
	let found = corners.iter().filter_map(|id| table.find(*id as u64));

	found.fold(Sum::default(), |total, point| total.with(Sum::of(point)))
}

impl Sum {
	fn of(point: Point) -> Sum {
		Sum { latitude: point.latitude as i64, longitude: point.longitude as i64, count: 1 }
	}

	fn with(self, other: Sum) -> Sum {
		let (latitude, longitude) =
			(self.latitude + other.latitude, self.longitude + other.longitude);

		Sum { latitude, longitude, count: self.count + other.count }
	}

	fn middle(self) -> Option<(i32, i32)> {
		if self.count == 0 {
			return None;
		}

		Some(((self.latitude / self.count) as i32, (self.longitude / self.count) as i32))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::read::points::PointWriter;
	use crate::shared::grid::Grid;
	use std::fs;

	fn scratch(name: &str) -> std::path::PathBuf {
		let dir = std::env::temp_dir().join(format!("atlas-{name}-{}", std::process::id()));
		fs::create_dir_all(&dir).unwrap();

		dir
	}

	fn corner_table(dir: &Path) -> PointTable {
		let path = dir.join("corners");
		let mut writer = PointWriter::create(&path).unwrap();
		for (id, latitude, longitude) in [(1, 0, 0), (2, 0, 10), (3, 10, 10), (4, 10, 0)] {
			writer.add(id, Point::plain(latitude, longitude)).unwrap();
		}

		writer.finish().unwrap();
		PointTable::open(&path).unwrap()
	}

	#[test]
	fn a_way_sits_in_the_middle_of_its_corners() {
		let dir = scratch("corners");
		let table = corner_table(&dir);
		let (closed, missing) = (corners(&table, &[1, 2, 3, 4, 1]), corners(&table, &[9]));
		let _ = fs::remove_dir_all(&dir);

		assert_eq!(closed.middle(), Some((5, 5)));
		assert_eq!(missing.middle(), None);
	}

	#[test]
	fn an_area_sits_in_the_middle_of_its_outer_ways() {
		let dir = scratch("areas");
		let table = corner_table(&dir);
		let mut places = Places::create(&dir, Grid::new(2_500_000).unwrap()).unwrap();
		let sums = vec![corners(&table, &[1, 2]), corners(&table, &[3, 4])];
		let ways = Ways { table, outers: &[10, 20], sums, places: &mut places };
		let middle = ways.around(&[10, 20, 30]).middle();
		let _ = fs::remove_dir_all(&dir);

		assert_eq!(middle, Some((5, 5)));
	}
}
