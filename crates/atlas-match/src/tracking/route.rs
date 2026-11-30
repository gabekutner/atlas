use serde::{Deserialize, Serialize};

use super::Tracker;
use crate::Point;
use crate::geometry::{Plane, bearing, between, closest_to_origin, meters, short_turn};

const ROUTE_REACH: f64 = 15.0;
const ROUTE_DEGREES: f64 = 120.0;
const ROUTE_LOOK: f64 = 1000.0;
const STOP_BEHIND: f64 = 30.0;
const ROUTE_MISSES: u32 = 2;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct Planned {
	line: Vec<Point>,
	along: Vec<f64>,
	stops: Vec<f64>,
	at: f64,
	on: bool,
	misses: u32,
}

impl Tracker {
	pub fn follow(&mut self, line: Vec<Point>, stops: Vec<f64>) {
		if line.len() < 2 {
			self.route = None;
			return;
		}

		let mut along = vec![0.0];
		for pair in line.windows(2) {
			along.push(along[along.len() - 1] + meters(pair[0], pair[1]));
		}

		self.route = Some(Planned { line, along, stops, at: 0.0, on: false, misses: 0 });
	}

	pub fn remaining(&self) -> Vec<Point> {
		self.route.as_ref().map_or_else(Vec::new, |route| route.onwards(f64::INFINITY))
	}
}

impl Planned {
	pub(super) fn fresh(&self) -> bool {
		self.on && self.misses == 0
	}

	pub(super) fn place(&mut self, p: Point, heading: Option<f64>) -> bool {
		let flat = Plane::new(p);
		let (mut best, mut found) = (ROUTE_REACH, None);

		for i in 1..self.line.len() {
			if self.along[i - 1] > self.at + ROUTE_LOOK {
				break;
			}

			if self.along[i] < self.at - ROUTE_REACH
				|| found.is_some_and(|found| self.along[i - 1] > found + ROUTE_REACH)
			{
				continue;
			}

			let (x, y, share) =
				closest_to_origin(flat.flat(self.line[i - 1]), flat.flat(self.line[i]));
			let way = bearing(self.line[i - 1], self.line[i]);
			let meters = self.along[i - 1] + share * (self.along[i] - self.along[i - 1]);
			let lined =
				heading.is_none_or(|heading| short_turn(heading - way).abs() <= ROUTE_DEGREES);

			if x.hypot(y) <= best && lined && meters >= self.at - ROUTE_REACH {
				(best, found) = (x.hypot(y), Some(meters));
			}
		}

		let Some(found) = found else {
			self.misses += 1;
			self.on = self.on && self.misses < ROUTE_MISSES;

			return self.on;
		};

		(self.on, self.misses, self.at) = (true, 0, found);

		true
	}

	pub(super) fn left(&self) -> f64 {
		self.along[self.along.len() - 1] - self.at
	}

	pub(super) fn onwards(&self, limit: f64) -> Vec<Point> {
		let mut line = Vec::new();

		for i in 1..self.line.len() {
			if self.along[i] <= self.at {
				continue;
			}

			if line.is_empty() {
				line.push(self.point_at(self.at));
			}

			if self.along[i] >= self.at + limit {
				line.push(self.point_at(self.at + limit));
				return line;
			}

			line.push(self.line[i]);
		}

		line
	}

	pub(super) fn stops_onwards(&self, limit: f64) -> Vec<Point> {
		let near = |stop: &&f64| **stop >= self.at - STOP_BEHIND && **stop <= self.at + limit;

		self.stops.iter().filter(near).map(|stop| self.point_at(*stop)).collect()
	}

	fn point_at(&self, meters: f64) -> Point {
		for i in 1..self.line.len() {
			if self.along[i] >= meters {
				let piece = self.along[i] - self.along[i - 1];

				if piece <= 0.0 {
					return self.line[i];
				}

				return between(
					self.line[i - 1],
					self.line[i],
					(meters - self.along[i - 1]) / piece,
				);
			}
		}

		self.line[self.line.len() - 1]
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::geometry::{METERS_PER_DEGREE, moved};
	use crate::network::Mode;
	use crate::testmap;
	use crate::tracking::tests::tracker_on;

	const START: Point = Point { latitude: 37.75, longitude: -122.45 };

	fn corner() -> Point {
		Point { latitude: 37.75 + 1000.0 / METERS_PER_DEGREE, longitude: -122.45 }
	}

	fn end() -> Point {
		moved(corner(), 1000.0, 0.0)
	}

	fn planned(stops: Vec<f64>) -> Tracker {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		tracker.follow(vec![START, corner(), end()], stops);

		tracker
	}

	fn route(tracker: &mut Tracker) -> &mut Planned {
		tracker.route.as_mut().unwrap()
	}

	#[test]
	fn a_position_close_to_the_route_and_heading_along_it_is_on_it() {
		let mut tracker = planned(vec![500.0, 1500.0]);
		let r = route(&mut tracker);

		assert!(r.place(moved(START, 5.0, 300.0), Some(2.0)));
		assert!((295.0..=305.0).contains(&r.at), "placed {:.0} m along", r.at);
	}

	#[test]
	fn a_position_far_from_the_route_or_heading_the_other_way_is_off_it() {
		let mut tracker = planned(vec![500.0, 1500.0]);

		assert!(!route(&mut tracker).place(moved(START, 40.0, 300.0), Some(0.0)));
		assert!(!route(&mut tracker).place(moved(START, 0.0, 300.0), Some(180.0)));
	}

	#[test]
	fn one_position_off_the_route_doesnt_leave_it() {
		let mut tracker = planned(vec![500.0, 1500.0]);
		let r = route(&mut tracker);
		r.place(moved(START, 0.0, 300.0), None);

		assert!(r.place(moved(START, 40.0, 320.0), None), "one position 40 m out left the route");
		assert!(
			!r.place(moved(START, 40.0, 340.0), None),
			"two positions in a row 40 m out stayed on it"
		);
	}

	#[test]
	fn the_route_ahead_runs_through_the_turn() {
		let mut tracker = planned(vec![500.0, 1500.0]);
		let r = route(&mut tracker);
		r.place(moved(START, 0.0, 900.0), Some(0.0));

		let ahead = r.onwards(300.0);
		assert!(ahead.len() == 3 && meters(ahead[1], corner()) <= 0.5, "{ahead:?}");
		assert!(meters(ahead[2], moved(corner(), 200.0, 0.0)) <= 1.0, "{ahead:?}");
	}

	#[test]
	fn going_back_along_the_route_is_off_it() {
		let mut tracker = planned(vec![500.0, 1500.0]);
		let r = route(&mut tracker);
		r.place(moved(START, 0.0, 900.0), None);
		r.place(moved(START, 0.0, 100.0), None);

		assert!(
			!r.place(moved(START, 0.0, 110.0), None),
			"800 m back along the route counted as on it"
		);
	}

	#[test]
	fn the_stops_ahead_are_the_ones_near_on_the_route() {
		let mut tracker = planned(vec![500.0, 1500.0]);
		let r = route(&mut tracker);
		r.place(moved(corner(), 300.0, 0.0), None);

		let stops = r.stops_onwards(300.0);
		assert!(
			stops.len() == 1 && meters(stops[0], moved(corner(), 500.0, 0.0)) <= 1.0,
			"{stops:?}"
		);
	}

	#[test]
	fn the_route_left_shrinks_as_a_position_moves_along_it() {
		let mut tracker = planned(vec![500.0, 1500.0]);
		let r = route(&mut tracker);
		r.place(moved(START, 0.0, 300.0), Some(0.0));

		assert!((1695.0..=1705.0).contains(&r.left()), "{:.0} m left", r.left());

		r.place(moved(corner(), 990.0, 0.0), Some(90.0));
		assert!(r.left() <= 15.0, "{:.0} m left just before the end", r.left());
	}

	#[test]
	fn what_remains_of_the_route_runs_from_the_position_to_the_end() {
		let mut tracker = planned(Vec::new());
		route(&mut tracker).place(moved(START, 0.0, 300.0), Some(0.0));

		let remaining = tracker.remaining();
		assert!(
			remaining.len() == 3 && meters(remaining[0], moved(START, 0.0, 300.0)) <= 1.0,
			"{remaining:?}"
		);
		assert_eq!(remaining[2], end());
		assert!(tracker_on(testmap::elm(), Mode::Driving).remaining().is_empty());
	}
}
