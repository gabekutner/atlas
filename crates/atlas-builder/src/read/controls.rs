use crate::read::Tags;
use crate::read::points::{Point, length};

pub const SIGNAL: u8 = 1;
pub const STOP: u8 = 2;
pub const GIVE_WAY: u8 = 3;

pub const FORWARD: u8 = 1;
pub const BACKWARD: u8 = 2;

const KIND_BITS: u8 = 0b11;
const SAME_CROSSING: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
	pub share: f64,
	pub kind: u8,
	pub directions: u8,
}

pub fn tagged(tags: &Tags) -> u8 {
	match tags.get("highway") {
		"traffic_signals" => pack(SIGNAL, facing(tags.get("traffic_signals:direction"))),
		"stop" => pack(STOP, facing(tags.get("direction"))),
		"give_way" => pack(GIVE_WAY, facing(tags.get("direction"))),
		_ => 0,
	}
}

pub fn kind_of(packed: u8) -> u8 {
	packed & KIND_BITS
}

pub fn along(points: &[Point], controls: &mut Vec<Control>) {
	let last = points.len() - 1;
	let total = length(points);
	let mut walked = 0.0;

	for (i, point) in points.iter().enumerate() {
		if i > 0 {
			walked += points[i - 1].meters_to(*point);
		}

		let kind = kind_of(point.control);

		if kind == 0 {
			continue;
		}

		if i == 0 && !same_crossing(kind, total, points[last]) {
			controls.push(Control { share: 0.0, kind, directions: BACKWARD });
		}

		if i == last && !same_crossing(kind, total, points[0]) {
			controls.push(Control { share: 1.0, kind, directions: FORWARD });
		}

		if i > 0 && i < last {
			let share = if total > 0.0 { walked / total } else { 0.0 };
			controls.push(between(kind, point.control >> 2, share));
		}
	}
}

fn pack(kind: u8, directions: u8) -> u8 {
	kind | directions << 2
}

fn facing(direction: &str) -> u8 {
	match direction {
		"forward" => FORWARD,
		"backward" => BACKWARD,
		"both" => FORWARD | BACKWARD,
		_ => 0,
	}
}

fn between(kind: u8, tagged: u8, share: f64) -> Control {
	let directions = match (tagged, kind) {
		(0, STOP | GIVE_WAY) if share >= 0.5 => FORWARD,
		(0, STOP | GIVE_WAY) => BACKWARD,
		(0, _) => FORWARD | BACKWARD,
		_ => tagged,
	};

	Control { share, kind, directions }
}

fn same_crossing(kind: u8, total: f64, other_end: Point) -> bool {
	kind == SIGNAL && total < SAME_CROSSING && kind_of(other_end.control) == SIGNAL
}

#[cfg(test)]
mod tests {
	use super::*;

	fn line(carried: &[u8]) -> Vec<Point> {
		let mut points = Vec::new();

		for (i, control) in carried.iter().enumerate() {
			let latitude = 377_500_000 + i as i32 * 8_983;
			points.push(Point { latitude, longitude: 0, index: 0, control: *control });
		}

		points
	}

	fn found(carried: &[u8]) -> Vec<Control> {
		let mut controls = Vec::new();
		along(&line(carried), &mut controls);

		for c in &mut controls {
			c.share = (c.share * 1000.0).round() / 1000.0;
		}

		controls
	}

	#[test]
	fn points_carry_lights_stop_signs_and_give_way_signs() {
		let light = Tags::new(vec![("highway", "traffic_signals")]);
		let stop = Tags::new(vec![("highway", "stop"), ("direction", "backward")]);
		let give_way = Tags::new(vec![("highway", "give_way"), ("direction", "forward")]);
		let crossing = Tags::new(vec![("highway", "crossing")]);

		assert_eq!(tagged(&light), pack(SIGNAL, 0));
		assert_eq!(tagged(&stop), pack(STOP, BACKWARD));
		assert_eq!(tagged(&give_way), pack(GIVE_WAY, FORWARD));
		assert_eq!(tagged(&crossing), 0);
		assert_eq!(kind_of(pack(GIVE_WAY, FORWARD | BACKWARD)), GIVE_WAY);
	}

	#[test]
	fn a_light_on_an_intersection_faces_the_traffic_arriving() {
		let at_end = found(&[0, 0, pack(SIGNAL, 0)]);
		let at_start = found(&[pack(SIGNAL, 0), 0, 0]);

		assert_eq!(at_end, vec![Control { share: 1.0, kind: SIGNAL, directions: FORWARD }]);
		assert_eq!(at_start, vec![Control { share: 0.0, kind: SIGNAL, directions: BACKWARD }]);
	}

	#[test]
	fn a_sign_between_intersections_faces_the_nearer_end() {
		let stop = found(&[0, 0, 0, pack(STOP, 0), 0]);
		let give_way = found(&[0, pack(GIVE_WAY, 0), 0, 0, 0]);

		assert_eq!(stop, vec![Control { share: 0.75, kind: STOP, directions: FORWARD }]);
		assert_eq!(give_way, vec![Control { share: 0.25, kind: GIVE_WAY, directions: BACKWARD }]);
	}

	#[test]
	fn tags_decide_the_direction_when_they_give_one() {
		let tagged = found(&[0, 0, 0, pack(STOP, BACKWARD), 0]);
		assert_eq!(tagged, vec![Control { share: 0.75, kind: STOP, directions: BACKWARD }]);
	}

	#[test]
	fn a_light_between_intersections_faces_both_ways() {
		let both = found(&[0, pack(SIGNAL, 0), 0]);
		assert_eq!(
			both,
			vec![Control { share: 0.5, kind: SIGNAL, directions: FORWARD | BACKWARD }]
		);
	}

	#[test]
	fn lights_at_both_ends_of_a_short_stretch_count_once() {
		let mut short = line(&[pack(SIGNAL, 0), pack(SIGNAL, 0)]);
		short[1].latitude = short[0].latitude + 2_000;
		let mut controls = Vec::new();
		along(&short, &mut controls);
		assert_eq!(controls, vec![]);

		let long = found(&[pack(SIGNAL, 0), pack(SIGNAL, 0)]);
		assert_eq!(long.len(), 2);
	}
}
