use crate::cells::network::Road;
use crate::read::controls::{self, Control};
use crate::roads::tile;

pub const CLASSES: usize = 16;

const FASTEST_CAR: f64 = 140.0;
const ASSUMED_SPEED: [f64; 9] = [100.0, 80.0, 60.0, 55.0, 45.0, 40.0, 30.0, 10.0, 15.0];
const LIVING_STREET_SPEED: f64 = 10.0;
const LIGHT_DELAY: f64 = 15.0;
const STOP_DELAY: f64 = 8.0;
const GIVE_WAY_DELAY: f64 = 3.0;
pub const TURN_DELAY: f64 = 6.0;
const SHARP_TURN_DELAY: f64 = 20.0;
pub const ABOUT_TURN_DELAY: f64 = 20.0;
const STRAIGHT_ON: f64 = 30.0;
const SHARP_TURN: f64 = 150.0;

const MOTORWAY: usize = 0;
const TRUNK: usize = 1;
const PRIMARY: usize = 2;
const CLOSE: f64 = 0.01;

pub type Ratios = [f64; CLASSES];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cost {
	pub wait: f32,
	pub seconds: [f32; CLASSES],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
	pub case: u8,
	pub cost: Cost,
}

impl Cost {
	pub const NOTHING: Cost = Cost { wait: 0.0, seconds: [0.0; CLASSES] };

	pub fn waiting(seconds: f64) -> Cost {
		Cost { wait: seconds as f32, ..Cost::NOTHING }
	}

	pub fn driving(road: &Road, backward: bool) -> Cost {
		let mut cost = Cost::waiting(road.waits[backward as usize] as f64);

		if (road.class as usize) < CLASSES {
			cost.seconds[road.class as usize] = (road.meters as f64 / (speed(road) / 3.6)) as f32;
		}

		cost
	}

	pub fn under(&self, ratios: &Ratios) -> f64 {
		let driving: f64 = self.seconds.iter().zip(ratios).map(|(&s, r)| s as f64 * r).sum();

		self.wait as f64 + driving
	}

	pub fn plus(mut self, other: &Cost) -> Cost {
		self.wait += other.wait;
		for (mine, theirs) in self.seconds.iter_mut().zip(other.seconds) {
			*mine += theirs;
		}

		self
	}
}

pub fn waits(along: &[Control]) -> [f32; 2] {
	let (start, end) = (0, tile::units(1.0));
	let mut waits = [0.0f32; 2];

	for control in along {
		let at = tile::units(control.share);
		let delay = delay(control.kind) as f32;

		if control.directions & controls::FORWARD != 0 && at > start {
			waits[0] += delay;
		}

		if control.directions & controls::BACKWARD != 0 && at < end {
			waits[1] += delay;
		}
	}

	waits
}

pub fn turn(degrees: f64) -> f64 {
	let change = short_way(degrees).abs();

	if change < STRAIGHT_ON {
		0.0
	} else if change <= SHARP_TURN {
		TURN_DELAY
	} else {
		SHARP_TURN_DELAY
	}
}

pub fn cases() -> Vec<Ratios> {
	let slower = [
		(vec![MOTORWAY], 2.0),
		(vec![MOTORWAY], 4.0),
		(vec![MOTORWAY, TRUNK], 4.0),
		(vec![MOTORWAY, TRUNK, PRIMARY], 4.0),
	];
	let mut cases = vec![[1.0; CLASSES]];

	for (classes, ratio) in slower {
		let mut case = [1.0; CLASSES];
		for class in classes {
			case[class] = ratio;
		}

		cases.push(case);
	}

	cases
}

pub fn keep(choices: &mut Vec<Choice>, found: Choice, cases: &[Ratios]) {
	let covered = |choice: &Choice| {
		cases
			.iter()
			.all(|ratios| choice.cost.under(ratios) <= found.cost.under(ratios) * (1.0 + CLOSE))
	};

	if !choices.iter().any(covered) {
		choices.push(found);
	}
}

pub fn quickest(choices: &[Choice], ratios: &Ratios) -> Option<(u32, f64)> {
	let timed =
		choices.iter().enumerate().map(|(at, choice)| (at as u32, choice.cost.under(ratios)));

	timed.min_by(|a, b| a.1.total_cmp(&b.1))
}

fn speed(road: &Road) -> f64 {
	if road.speed > 0 {
		return (road.speed as f64).min(FASTEST_CAR);
	}

	ASSUMED_SPEED.get(road.class as usize).copied().unwrap_or(LIVING_STREET_SPEED)
}

fn delay(kind: u8) -> f64 {
	match kind {
		controls::SIGNAL => LIGHT_DELAY,
		controls::STOP => STOP_DELAY,
		controls::GIVE_WAY => GIVE_WAY_DELAY,
		_ => 0.0,
	}
}

fn short_way(degrees: f64) -> f64 {
	if degrees > 180.0 {
		degrees - 360.0
	} else if degrees < -180.0 {
		degrees + 360.0
	} else {
		degrees
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn driving(class: usize, seconds: f32) -> Cost {
		let mut cost = Cost::NOTHING;
		cost.seconds[class] = seconds;

		cost
	}

	#[test]
	fn a_road_takes_its_length_at_its_speed_plus_its_waits() {
		let mut road = Road::street(0, 0);
		road.waits = [15.0, 0.0];
		let (forward, backward) = (Cost::driving(&road, false), Cost::driving(&road, true));

		assert_eq!(forward.seconds[6] as f64, (100.0f64 / (30.0 / 3.6)) as f32 as f64);
		assert_eq!((forward.wait, backward.wait), (15.0, 0.0));
	}

	#[test]
	fn a_light_counts_for_the_traffic_it_faces() {
		let both = Control { share: 0.5, kind: controls::SIGNAL, directions: 3 };
		let at_end = Control { share: 1.0, kind: controls::STOP, directions: controls::FORWARD };

		assert_eq!(waits(&[both]), [15.0, 15.0]);
		assert_eq!(waits(&[at_end]), [8.0, 0.0]);
	}

	#[test]
	fn turns_cost_more_the_sharper_they_are() {
		assert_eq!(turn(10.0), 0.0);
		assert_eq!(turn(-90.0), TURN_DELAY);
		assert_eq!(turn(170.0), SHARP_TURN_DELAY);
		assert_eq!(turn(350.0), 0.0);
	}

	#[test]
	fn a_path_found_again_under_another_case_is_kept_once() {
		let (cases, mut choices) = (cases(), Vec::new());
		keep(&mut choices, Choice { case: 0, cost: driving(MOTORWAY, 60.0) }, &cases);
		keep(&mut choices, Choice { case: 1, cost: driving(MOTORWAY, 60.001) }, &cases);
		keep(&mut choices, Choice { case: 2, cost: driving(6, 100.0) }, &cases);

		assert_eq!(choices.len(), 2);
		assert_eq!(choices[1].case, 2);
	}

	#[test]
	fn a_path_barely_quicker_under_every_case_is_not_kept() {
		let (cases, mut choices) = (cases(), Vec::new());
		let mut mixed = driving(MOTORWAY, 30.0);
		mixed.seconds[6] = 70.0;
		let mut barely = driving(MOTORWAY, 29.9);
		barely.seconds[6] = 69.9;

		keep(&mut choices, Choice { case: 0, cost: mixed }, &cases);
		keep(&mut choices, Choice { case: 1, cost: barely }, &cases);

		assert_eq!(choices.len(), 1);
	}

	#[test]
	fn slowness_picks_the_quickest_kept_path() {
		let (fast, slow_road) = (driving(MOTORWAY, 60.0), driving(6, 100.0));
		let choices = [Choice { case: 0, cost: fast }, Choice { case: 2, cost: slow_road }];
		let mut slow = [1.0; CLASSES];
		slow[MOTORWAY] = 4.0;

		assert_eq!(quickest(&choices, &[1.0; CLASSES]), Some((0, 60.0)));
		assert_eq!(quickest(&choices, &slow), Some((1, 100.0)));
		assert_eq!(quickest(&[], &slow), None);
	}
}
