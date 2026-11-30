use serde::{Deserialize, Serialize};

use crate::Point;

pub const METERS_PER_DEGREE: f64 = 111_319.49;

pub fn meters(a: Point, b: Point) -> f64 {
	let shrink = ((a.latitude + b.latitude) / 2.0).to_radians().cos();
	let east = short_turn(b.longitude - a.longitude) * shrink;

	east.hypot(b.latitude - a.latitude) * METERS_PER_DEGREE
}

pub fn bearing(from: Point, to: Point) -> f64 {
	let (east, north) = Plane::new(from).flat(to);

	(east.atan2(north).to_degrees() + 360.0) % 360.0
}

pub fn moved(from: Point, east: f64, north: f64) -> Point {
	Plane::new(from).point(east, north)
}

pub fn between(a: Point, b: Point, share: f64) -> Point {
	let latitude = a.latitude + (b.latitude - a.latitude) * share;
	let longitude = a.longitude + short_turn(b.longitude - a.longitude) * share;

	Point { latitude, longitude }
}

pub fn short_turn(degrees: f64) -> f64 {
	if degrees > 180.0 {
		degrees - 360.0
	} else if degrees < -180.0 {
		degrees + 360.0
	} else {
		degrees
	}
}

pub fn closest_to_origin(a: (f64, f64), b: (f64, f64)) -> (f64, f64, f64) {
	let (dx, dy) = (b.0 - a.0, b.1 - a.1);
	let length = dx * dx + dy * dy;

	if length == 0.0 {
		return (a.0, a.1, 0.0);
	}

	let along = (-(a.0 * dx + a.1 * dy) / length).clamp(0.0, 1.0);

	(a.0 + along * dx, a.1 + along * dy, along)
}

pub fn length(line: &[Point]) -> f64 {
	line.windows(2).fold(0.0, |total, pair| total + meters(pair[0], pair[1]))
}

pub fn stretch(line: &[Point], low: f64, high: f64) -> Vec<Point> {
	let total = length(line);
	let mut part = vec![along(line, low * total)];
	let mut walked = 0.0;

	for i in 1..line.len().saturating_sub(1) {
		walked += meters(line[i - 1], line[i]);

		if walked > low * total && walked < high * total {
			part.push(line[i]);
		}
	}

	part.push(along(line, high * total));

	part
}

pub fn trim(line: &[Point], limit: f64) -> Vec<Point> {
	let total = length(line);

	if total <= limit || total == 0.0 {
		return line.to_vec();
	}

	stretch(line, 0.0, limit / total)
}

pub fn join(line: &mut Vec<Point>, next: &[Point]) {
	let repeated = line.last().is_some() && line.last() == next.first();

	line.extend_from_slice(if repeated { &next[1..] } else { next });
}

pub fn bearing_at(line: &[Point], fraction: f64) -> f64 {
	let total = length(line);
	let mut walked = 0.0;

	for i in 1..line.len() {
		walked += meters(line[i - 1], line[i]);

		if fraction * total <= walked || i == line.len() - 1 {
			return bearing(line[i - 1], line[i]);
		}
	}

	0.0
}

fn along(line: &[Point], distance: f64) -> Point {
	let mut distance = distance;

	for i in 1..line.len() {
		let piece = meters(line[i - 1], line[i]);

		if distance <= piece && piece > 0.0 {
			return between(line[i - 1], line[i], distance / piece);
		}

		distance -= piece;
	}

	line[line.len() - 1]
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Plane {
	pub origin: Point,
	pub shrink: f64,
}

impl Plane {
	pub fn new(origin: Point) -> Plane {
		Plane { origin, shrink: origin.latitude.to_radians().cos() }
	}

	pub fn flat(self, q: Point) -> (f64, f64) {
		let east = short_turn(q.longitude - self.origin.longitude) * self.shrink;

		(east * METERS_PER_DEGREE, (q.latitude - self.origin.latitude) * METERS_PER_DEGREE)
	}

	pub fn point(self, east: f64, north: f64) -> Point {
		let latitude = self.origin.latitude + north / METERS_PER_DEGREE;
		let longitude = self.origin.longitude + east / (self.shrink * METERS_PER_DEGREE);

		Point { latitude, longitude }
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const SALT_LAKE: Point = Point { latitude: 40.75, longitude: -111.85 };

	fn near(a: f64, b: f64) -> bool {
		(a - b).abs() < 1e-6
	}

	#[test]
	fn a_degree_north_is_the_same_everywhere() {
		let north = Point { latitude: 41.75, longitude: -111.85 };

		assert!(near(meters(SALT_LAKE, north), METERS_PER_DEGREE));
	}

	#[test]
	fn a_degree_east_shrinks_away_from_the_equator() {
		let east = Point { latitude: 40.75, longitude: -110.85 };
		let shrink = 40.75f64.to_radians().cos();

		assert!(near(meters(SALT_LAKE, east), METERS_PER_DEGREE * shrink));
	}

	#[test]
	fn distances_cross_the_date_line_the_short_way() {
		let west = Point { latitude: 0.0, longitude: 179.9 };
		let east = Point { latitude: 0.0, longitude: -179.9 };

		assert!(near(meters(west, east), 0.2 * METERS_PER_DEGREE));
		assert!(near(between(west, east, 0.5).longitude.abs(), 180.0));
	}

	#[test]
	fn bearings_go_clockwise_from_north() {
		let north = moved(SALT_LAKE, 0.0, 100.0);
		let east = moved(SALT_LAKE, 100.0, 0.0);
		let west = moved(SALT_LAKE, -100.0, 0.0);

		assert!(near(bearing(SALT_LAKE, north), 0.0));
		assert!(near(bearing(SALT_LAKE, east), 90.0));
		assert!(near(bearing(SALT_LAKE, west), 270.0));
	}

	#[test]
	fn moving_and_flattening_undo_each_other() {
		let plane = Plane::new(SALT_LAKE);
		let (east, north) = plane.flat(plane.point(120.0, -45.0));

		assert!(near(east, 120.0) && near(north, -45.0));
		assert!((meters(SALT_LAKE, moved(SALT_LAKE, 30.0, 40.0)) - 50.0).abs() < 0.001);
	}

	#[test]
	fn cuts_a_stretch_out_of_a_line() {
		let line = [SALT_LAKE, moved(SALT_LAKE, 0.0, 100.0), moved(SALT_LAKE, 100.0, 100.0)];
		let middle = stretch(&line, 0.25, 0.75);

		assert_eq!(middle.len(), 3);
		assert!(meters(middle[0], moved(SALT_LAKE, 0.0, 50.0)) < 0.01);
		assert_eq!(middle[1], line[1]);
		assert!(meters(middle[2], moved(SALT_LAKE, 50.0, 100.0)) < 0.01);
		assert!((length(&trim(&line, 120.0)) - 120.0).abs() < 0.01);
	}

	#[test]
	fn joins_lines_without_repeating_the_point_they_share() {
		let mut line = vec![SALT_LAKE, moved(SALT_LAKE, 0.0, 10.0)];
		join(&mut line, &[moved(SALT_LAKE, 0.0, 10.0), moved(SALT_LAKE, 0.0, 20.0)]);

		assert_eq!(line.len(), 3);
	}

	#[test]
	fn finds_which_way_a_line_runs_part_way_along() {
		let line = [SALT_LAKE, moved(SALT_LAKE, 0.0, 100.0), moved(SALT_LAKE, 100.0, 100.0)];

		assert!(near(bearing_at(&line, 0.25), 0.0));
		assert!((bearing_at(&line, 0.75) - 90.0).abs() < 0.01);
	}

	#[test]
	fn finds_the_closest_point_on_a_line_to_the_origin() {
		assert_eq!(closest_to_origin((-1.0, 2.0), (1.0, 2.0)), (0.0, 2.0, 0.5));
		assert_eq!(closest_to_origin((1.0, 1.0), (3.0, 1.0)), (1.0, 1.0, 0.0));
		assert_eq!(closest_to_origin((2.0, 2.0), (2.0, 2.0)), (2.0, 2.0, 0.0));
	}
}
