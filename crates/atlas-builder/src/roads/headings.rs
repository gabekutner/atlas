use crate::read::points::Point;

const LOOK: f64 = 10.0;

pub fn at_ends(points: &[Point]) -> [u8; 2] {
	let last = points.len() - 1;
	let (mut ahead, mut walked) = (last, 0.0);

	for i in 1..=last {
		walked += points[i - 1].meters_to(points[i]);

		if walked >= LOOK {
			ahead = i;
			break;
		}
	}

	let (mut behind, mut walked) = (0, 0.0);

	for i in (0..last).rev() {
		walked += points[i].meters_to(points[i + 1]);

		if walked >= LOOK {
			behind = i;
			break;
		}
	}

	[byte(points[0].bearing_to(points[ahead])), byte(points[behind].bearing_to(points[last]))]
}

fn byte(degrees: f64) -> u8 {
	((degrees / 360.0 * 256.0).round() as u32 % 256) as u8
}

#[cfg(test)]
mod tests {
	use super::*;

	fn point(north: i32, east: i32) -> Point {
		Point::plain(377_500_000 + north * 900, east * 1_136)
	}

	#[test]
	fn a_straight_road_keeps_one_direction() {
		assert_eq!(at_ends(&[point(0, 0), point(50, 0)]), [0, 0]);
		assert_eq!(at_ends(&[point(0, 0), point(0, 50)]), [64, 64]);
		assert_eq!(at_ends(&[point(0, 0), point(-50, 0)]), [128, 128]);
		assert_eq!(at_ends(&[point(0, 0), point(0, -50)]), [192, 192]);
	}

	#[test]
	fn a_road_that_bends_leaves_one_way_and_arrives_another() {
		assert_eq!(at_ends(&[point(0, 0), point(50, 0), point(50, 50)]), [0, 64]);
	}

	#[test]
	fn a_kink_at_the_very_end_is_looked_past() {
		let kinked = [point(0, 0), point(0, 1), point(50, 1), point(50, 0)];
		let [out, into] = at_ends(&kinked);

		assert!(out < 8, "out = {out}");
		assert!(!(8..=248).contains(&into), "into = {into}");
	}
}
