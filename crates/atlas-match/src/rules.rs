use std::io::Result;

use atlas_reader::tile::{CAR_BACKWARD, CAR_FORWARD, FOOT, Segment, Tile};

use crate::Point;
use crate::geometry::{short_turn, stretch};
use crate::network::{Class, Holder, Mode, Road};

pub const WALKING_SPEED: f64 = 5.0;
pub const FASTEST_CAR: f64 = 140.0;
pub const TURN_DELAY: f64 = 6.0;
pub const SHARP_TURN_DELAY: f64 = 20.0;
pub const ABOUT_TURN_DELAY: f64 = 20.0;
pub const STRAIGHT_ON: f64 = 30.0;
pub const SHARP_TURN: f64 = 150.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leg {
	pub tile: u32,
	pub segment: usize,
	pub from: f64,
	pub to: f64,
	pub backward: bool,
}

impl Leg {
	pub fn on(tile: u32, segment: usize, backward: bool) -> Leg {
		Leg { tile, segment, backward, ..Leg::default() }
	}

	pub fn whole(tile: u32, segment: usize, backward: bool) -> Leg {
		let (from, to) = if backward { (1.0, 0.0) } else { (0.0, 1.0) };

		Leg { tile, segment, from, to, backward }
	}

	pub fn from_key(key: u64) -> Leg {
		Leg::on((key >> 32) as u32, ((key as u32) >> 1) as usize, key & 1 == 1)
	}

	pub fn key(self) -> u64 {
		(self.tile as u64) << 32 | (self.segment as u64) << 1 | self.backward as u64
	}

	pub fn end(self, s: &Segment) -> (u32, usize) {
		if self.backward { (self.tile, s.from as usize) } else { (s.to_tile, s.to as usize) }
	}

	pub fn turns_back(self, next: Leg) -> bool {
		self.tile == next.tile && self.segment == next.segment && self.backward != next.backward
	}

	pub fn heading(self, s: &Segment, arriving: bool) -> f64 {
		let stored = if self.backward == arriving { s.leaves } else { s.arrives };

		stored + turn_around(self.backward)
	}

	pub fn reversed(self) -> Leg {
		Leg { backward: true, ..self }
	}

	pub fn share(self) -> f64 {
		(self.to - self.from).abs()
	}

	pub fn line(self, shape: &[Point]) -> Vec<Point> {
		let mut line = stretch(shape, self.from.min(self.to), self.from.max(self.to));

		if self.backward {
			line.reverse();
		}

		line
	}
}

pub fn turn_around(backward: bool) -> f64 {
	if backward { 180.0 } else { 0.0 }
}

impl Mode {
	pub fn may(self, s: &Segment, backward: bool) -> bool {
		let wanted = if self == Mode::Walking {
			FOOT
		} else if backward {
			CAR_BACKWARD
		} else {
			CAR_FORWARD
		};

		s.flags & wanted != 0
	}

	pub fn banned(self, meeting: &Tile, junction: usize, arrived: Leg, next: Leg) -> bool {
		let (from, to) = ((arrived.tile, arrived.segment as u32), (next.tile, next.segment as u32));

		self == Mode::Driving && meeting.banned(junction as u32, from, to)
	}

	pub fn turn(
		self,
		arrived: Leg,
		by: &Segment,
		next: Leg,
		onto: &Segment,
		dead_end: bool,
	) -> Option<f64> {
		let back = arrived.turns_back(next);

		if back && !dead_end {
			return None;
		}

		if self != Mode::Driving || arrived.share() == 0.0 {
			return Some(0.0);
		}

		if back {
			return Some(ABOUT_TURN_DELAY);
		}

		let change = short_turn(next.heading(onto, false) - arrived.heading(by, true)).abs();

		Some(if change < STRAIGHT_ON {
			0.0
		} else if change <= SHARP_TURN {
			TURN_DELAY
		} else {
			SHARP_TURN_DELAY
		})
	}

	pub fn speed(self, road: &Road) -> f64 {
		if self == Mode::Walking {
			WALKING_SPEED
		} else if road.speed_limit > 0 {
			(road.speed_limit as f64).min(FASTEST_CAR)
		} else {
			assumed_speed(road.class)
		}
	}
}

fn assumed_speed(class: Class) -> f64 {
	match class {
		Class::Motorway => 100.0,
		Class::Trunk => 80.0,
		Class::Primary => 60.0,
		Class::Secondary => 55.0,
		Class::Tertiary => 45.0,
		Class::Unclassified => 40.0,
		Class::Residential => 30.0,
		Class::Service => 15.0,
		_ => 10.0,
	}
}

impl Holder {
	pub fn dead_end(
		&self,
		meeting: &Tile,
		junction: usize,
		arrived: Leg,
		mode: Mode,
	) -> Result<bool> {
		for link in meeting.links(junction) {
			if link.tile == arrived.tile && link.segment as usize == arrived.segment {
				continue;
			}

			let stored = self.needed(link.tile)?;
			let next = Leg::on(link.tile, link.segment as usize, link.ends);

			if mode.may(&stored.segment(next.segment), link.ends)
				&& !mode.banned(meeting, junction, arrived, next)
			{
				return Ok(false);
			}
		}

		Ok(true)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::testmap;

	fn road(leaves: f64) -> Segment {
		let mut road = Holder::new(testmap::elm()).needed(testmap::elm_tile()).unwrap().segment(0);
		(road.leaves, road.arrives) = (leaves, 0.0);

		road
	}

	#[test]
	fn only_sharp_changes_of_direction_count_as_turns() {
		let arrived = Leg { tile: 1, segment: 1, from: 0.0, to: 1.0, backward: false };

		for (leaves, want) in [
			(10.0, 0.0),
			(350.0, 0.0),
			(90.0, TURN_DELAY),
			(270.0, TURN_DELAY),
			(175.0, SHARP_TURN_DELAY),
		] {
			assert_eq!(
				Mode::Driving.turn(arrived, &road(0.0), Leg::on(1, 2, false), &road(leaves), false),
				Some(want)
			);
		}
	}

	#[test]
	fn a_route_that_starts_at_an_intersection_does_not_turn_out_of_it() {
		let standing = Leg { tile: 1, segment: 1, from: 1.0, to: 1.0, backward: false };

		assert_eq!(
			Mode::Driving.turn(standing, &road(0.0), Leg::on(1, 2, false), &road(90.0), false),
			Some(0.0)
		);
	}

	#[test]
	fn going_straight_back_is_only_allowed_at_a_dead_end() {
		let arrived = Leg { tile: 1, segment: 1, from: 0.0, to: 1.0, backward: false };
		let back = Leg { tile: 1, segment: 1, from: 1.0, to: 0.0, backward: true };

		assert_eq!(Mode::Driving.turn(arrived, &road(0.0), back, &road(0.0), false), None);
		assert_eq!(
			Mode::Driving.turn(arrived, &road(0.0), back, &road(0.0), true),
			Some(ABOUT_TURN_DELAY)
		);
	}

	#[test]
	fn speed_is_the_limit_or_a_guess_from_the_kind_of_road() {
		let posted = Road {
			name: String::new(),
			class: Class::Residential,
			speed_limit: 40,
			one_way: false,
		};
		let unposted = Road { speed_limit: 0, ..posted.clone() };

		assert_eq!(Mode::Driving.speed(&posted), 40.0);
		assert_eq!(Mode::Driving.speed(&unposted), 30.0);
		assert_eq!(Mode::Walking.speed(&posted), WALKING_SPEED);
	}

	#[test]
	fn a_leg_keys_back_to_itself() {
		let leg = Leg::on(736070, 12, true);

		assert_eq!(Leg::from_key(leg.key()), leg);
	}
}
