use std::collections::HashMap;

use crate::read::restrictions::Restrictions;
use crate::roads::tile::Address;

#[derive(Clone, Copy)]
pub struct Side {
	pub way: i64,
	pub segment: Address,
}

struct Meeting {
	junction: Address,
	sides: Vec<Side>,
}

#[derive(Default)]
pub struct Meetings {
	at: HashMap<i64, Meeting>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
	pub junction: Address,
	pub from: Address,
	pub to: Address,
}

impl Meetings {
	pub fn add(&mut self, via: i64, junction: Address, side: Side) {
		let meeting = self.at.entry(via).or_insert(Meeting { junction, sides: Vec::new() });
		meeting.sides.push(side);
	}
}

impl Turn {
	pub fn bytes(self) -> [u8; 20] {
		let parts =
			[self.junction.index, self.from.tile, self.from.index, self.to.tile, self.to.index];
		let mut record = [0u8; 20];

		for (i, part) in parts.iter().enumerate() {
			record[i * 4..i * 4 + 4].copy_from_slice(&part.to_le_bytes());
		}

		record
	}
}

pub fn banned(restrictions: &Restrictions, meetings: &Meetings) -> Vec<Turn> {
	let mut turns = Vec::new();

	for restriction in restrictions.all() {
		let Some(meeting) = meetings.at.get(&restriction.via) else {
			continue;
		};

		let (Some(from), Some(to)) =
			(end_at(restriction.from, meeting), end_at(restriction.to, meeting))
		else {
			continue;
		};

		if !restriction.only {
			turns.push(Turn { junction: meeting.junction, from, to });
			continue;
		}

		for side in &meeting.sides {
			if side.segment != to {
				turns.push(Turn { junction: meeting.junction, from, to: side.segment });
			}
		}
	}

	turns
}

fn end_at(way: i64, meeting: &Meeting) -> Option<Address> {
	let mut ends = meeting.sides.iter().filter(|side| side.way == way);

	match (ends.next(), ends.next()) {
		(Some(side), None) => Some(side.segment),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::read::restrictions::Restriction;

	const VIA: i64 = 50;

	fn at(tile: u32, index: u32) -> Address {
		Address { tile, index }
	}

	fn crossing() -> Meetings {
		let mut meetings = Meetings::default();

		for (way, segment) in [(1, 10), (2, 20), (3, 30)] {
			meetings.add(VIA, at(7, 4), Side { way, segment: at(7, segment) });
		}

		meetings
	}

	fn restricted(from: i64, to: i64, only: bool) -> Restrictions {
		let mut restrictions = Restrictions::default();
		restrictions.add(Restriction { from, via: VIA, to, only });

		restrictions
	}

	fn pairs(turns: &[Turn]) -> Vec<(u32, u32)> {
		turns.iter().map(|turn| (turn.from.index, turn.to.index)).collect()
	}

	#[test]
	fn a_no_turn_bans_that_one_turn() {
		let turns = banned(&restricted(1, 2, false), &crossing());

		assert_eq!(pairs(&turns), vec![(10, 20)]);
		assert_eq!((turns[0].junction.tile, turns[0].junction.index), (7, 4));
	}

	#[test]
	fn an_only_turn_bans_every_other_way_on() {
		let turns = banned(&restricted(1, 2, true), &crossing());

		assert_eq!(pairs(&turns), vec![(10, 10), (10, 30)]);
	}

	#[test]
	fn a_restriction_on_a_road_that_was_not_kept_bans_nothing() {
		assert!(banned(&restricted(1, 9, false), &crossing()).is_empty());
		assert!(banned(&restricted(9, 2, true), &crossing()).is_empty());
	}

	#[test]
	fn a_road_meeting_the_point_twice_is_left_alone() {
		let mut meetings = crossing();
		meetings.add(VIA, at(7, 4), Side { way: 1, segment: at(7, 11) });

		assert!(banned(&restricted(1, 2, false), &meetings).is_empty());
	}

	#[test]
	fn a_restriction_at_a_point_no_road_meets_bans_nothing() {
		let mut restrictions = Restrictions::default();
		restrictions.add(Restriction { from: 1, via: 99, to: 2, only: false });

		assert!(banned(&restrictions, &crossing()).is_empty());
	}

	#[test]
	fn a_turn_is_laid_out_as_five_numbers() {
		let turn = Turn { junction: at(7, 4), from: at(7, 10), to: at(8, 20) };

		assert_eq!(&turn.bytes()[0..4], &[4, 0, 0, 0]);
		assert_eq!(&turn.bytes()[4..12], &[7, 0, 0, 0, 10, 0, 0, 0]);
		assert_eq!(&turn.bytes()[12..20], &[8, 0, 0, 0, 20, 0, 0, 0]);
	}
}
