use std::path::Path;

use osmpbf::{PrimitiveBlock, RelMemberType, Relation, Way};

use crate::read::restrictions::{self, Restriction, Restrictions};
use crate::read::{Pass, Tags, scan};
use crate::roads::road_of;
use crate::shared::sort::Sorter;
use crate::{Result, SORT_LIMIT};

pub struct Wanted {
	pub roads: u64,
	pub points: Sorter,
	pub restrictions: Restrictions,
}

pub fn read(extract: &str, work: &Path) -> Result<Wanted> {
	let points = Sorter::new(work, "points-wanted", SORT_LIMIT);
	let mut wanted = Wanted { roads: 0, points, restrictions: Restrictions::default() };
	scan(extract, &mut wanted)?;

	Ok(wanted)
}

impl Pass for Wanted {
	fn block(&mut self, block: &PrimitiveBlock) -> Result<()> {
		for group in block.groups() {
			for way in group.ways() {
				self.way(&way)?;
			}

			for relation in group.relations() {
				self.relation(&relation);
			}
		}

		Ok(())
	}
}

impl Wanted {
	fn way(&mut self, way: &Way) -> Result<()> {
		if way.refs().len() < 2 || road_of(way).is_none() {
			return Ok(());
		}

		self.roads += 1;

		for id in way.refs() {
			self.points.add(id as u64)?;
		}

		self.points.add(way.refs().next().unwrap() as u64)?;
		self.points.add(way.refs().last().unwrap() as u64)?;

		Ok(())
	}

	fn relation(&mut self, relation: &Relation) {
		let Some(only) = restrictions::only(&Tags::new(relation.tags().collect())) else {
			return;
		};

		let (mut from, mut via, mut to) = (Vec::new(), Vec::new(), Vec::new());

		for member in relation.members() {
			match (member.role().unwrap_or(""), member.member_type) {
				("from", RelMemberType::Way) => from.push(member.member_id),
				("to", RelMemberType::Way) => to.push(member.member_id),
				("via", RelMemberType::Node) => via.push(member.member_id),
				("via", _) => return,
				_ => {}
			}
		}

		if from.len() == 1 && via.len() == 1 && to.len() == 1 {
			self.restrictions.add(Restriction { from: from[0], via: via[0], to: to[0], only });
		}
	}
}
