use serde::{Deserialize, Serialize};

use crate::Point;
use crate::geometry::meters;
use crate::network::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
	Sample,
	CoordinatesOutOfRange,
	NullIsland,
	AccuracyMissing,
	RecordedInFuture,
	Stale,
	OutOfOrder,
	Duplicate,
	AccuracyTooPoor,
	Simulated,
	ImpossibleJump,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Activity {
	Still,
	Walking,
	OnFoot,
	Running,
	OnBicycle,
	InVehicle,
	Unknown,
}

#[derive(Clone, Debug)]
pub struct Report {
	pub at: f64,
	pub received: f64,
	pub point: Point,
	pub accuracy: f64,
	pub speed: f64,
	pub speed_accuracy: f64,
	pub heading: f64,
	pub heading_accuracy: f64,
	pub activity: String,
	pub sample: bool,
	pub simulated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Fix {
	pub at: f64,
	pub point: Point,
	pub accuracy: f64,
	pub speed: Option<f64>,
	pub speed_accuracy: Option<f64>,
	pub heading: Option<f64>,
	pub heading_accuracy: Option<f64>,
	pub activity: Option<Activity>,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
	pub clock_drift: f64,
	pub age: f64,
	pub speed: f64,
	pub heading_speed: f64,
	pub accuracy: f64,
	pub simulated: bool,
	pub jump_rejections: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Cleaner {
	#[serde(skip)]
	limits: Limits,
	heard: Option<f64>,
	last_at: Option<f64>,
	reference: Option<Fix>,
	jump_rejections: u32,
}

impl Reason {
	pub fn name(self) -> &'static str {
		match self {
			Reason::Sample => "sample",
			Reason::CoordinatesOutOfRange => "coordinates_out_of_range",
			Reason::NullIsland => "null_island",
			Reason::AccuracyMissing => "accuracy_missing",
			Reason::RecordedInFuture => "recorded_in_future",
			Reason::Stale => "stale",
			Reason::OutOfOrder => "out_of_order",
			Reason::Duplicate => "duplicate",
			Reason::AccuracyTooPoor => "accuracy_too_poor",
			Reason::Simulated => "simulated",
			Reason::ImpossibleJump => "impossible_jump",
		}
	}
}

impl Activity {
	pub fn named(name: &str) -> Activity {
		match name {
			"still" => Activity::Still,
			"walking" => Activity::Walking,
			"on_foot" => Activity::OnFoot,
			"running" => Activity::Running,
			"on_bicycle" => Activity::OnBicycle,
			"in_vehicle" => Activity::InVehicle,
			_ => Activity::Unknown,
		}
	}

	pub fn mode(self) -> Mode {
		match self {
			Activity::Walking | Activity::OnFoot | Activity::Running => Mode::Walking,
			_ => Mode::Driving,
		}
	}
}

impl Fix {
	pub fn new(at: f64, point: Point, accuracy: f64) -> Fix {
		let (speed, speed_accuracy, heading, heading_accuracy, activity) =
			(None, None, None, None, None);

		Fix { at, point, accuracy, speed, speed_accuracy, heading, heading_accuracy, activity }
	}
}

impl Default for Limits {
	fn default() -> Limits {
		let (clock_drift, age, speed, heading_speed, accuracy) = (10.0, 120.0, 70.0, 0.5, 100.0);

		Limits {
			clock_drift,
			age,
			speed,
			heading_speed,
			accuracy,
			simulated: false,
			jump_rejections: 3,
		}
	}
}

impl Limits {
	fn check(&self, r: &Report) -> Result<(), Reason> {
		let (latitude, longitude) = (r.point.latitude, r.point.longitude);

		if r.sample {
			Err(Reason::Sample)
		} else if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
			Err(Reason::CoordinatesOutOfRange)
		} else if latitude == 0.0 && longitude == 0.0 {
			Err(Reason::NullIsland)
		} else if r.accuracy <= 0.0 {
			Err(Reason::AccuracyMissing)
		} else if r.at > r.received + self.clock_drift {
			Err(Reason::RecordedInFuture)
		} else if r.received - r.at > self.age {
			Err(Reason::Stale)
		} else {
			Ok(())
		}
	}

	fn fix(&self, r: &Report) -> Fix {
		let speed = self.speed(r.speed);
		let heading = self.heading(r.heading, speed);
		let (speed_accuracy, heading_accuracy) =
			(accuracy_of(r.speed_accuracy, speed), accuracy_of(r.heading_accuracy, heading));
		let activity = Some(Activity::named(&r.activity));

		Fix {
			at: r.at,
			point: r.point,
			accuracy: r.accuracy,
			speed,
			speed_accuracy,
			heading,
			heading_accuracy,
			activity,
		}
	}

	fn speed(&self, speed: f64) -> Option<f64> {
		(0.0..=self.speed).contains(&speed).then_some(speed)
	}

	fn heading(&self, heading: f64, speed: Option<f64>) -> Option<f64> {
		if !(0.0..=360.0).contains(&heading)
			|| speed.is_some_and(|speed| speed < self.heading_speed)
		{
			return None;
		}

		Some(heading % 360.0)
	}
}

fn accuracy_of(accuracy: f64, value: Option<f64>) -> Option<f64> {
	(accuracy > 0.0 && value.is_some()).then_some(accuracy)
}

impl Cleaner {
	pub fn new(limits: Limits) -> Cleaner {
		Cleaner { limits, heard: None, last_at: None, reference: None, jump_rejections: 0 }
	}

	pub fn clean(&mut self, r: &Report) -> Result<Fix, Reason> {
		self.limits.check(r)?;

		if let Some(heard) = self.heard
			&& r.received - heard > self.limits.age
		{
			(self.last_at, self.reference, self.jump_rejections) = (None, None, 0);
		}

		self.heard = Some(r.received);
		let fix = self.limits.fix(r);

		self.accept(&fix)?;
		self.plausible(&fix, r.simulated)?;

		Ok(fix)
	}

	fn accept(&mut self, fix: &Fix) -> Result<(), Reason> {
		match self.last_at {
			Some(last) if fix.at == last => return Err(Reason::Duplicate),
			Some(last) if fix.at < last => return Err(Reason::OutOfOrder),
			_ => {}
		}

		self.last_at = Some(fix.at);

		Ok(())
	}

	fn plausible(&mut self, fix: &Fix, simulated: bool) -> Result<(), Reason> {
		if fix.accuracy > self.limits.accuracy {
			return Err(Reason::AccuracyTooPoor);
		}

		if simulated && !self.limits.simulated {
			return Err(Reason::Simulated);
		}

		if let Some(reference) = self.reference
			&& self.jumped(&reference, fix)
			&& self.jump_rejections < self.limits.jump_rejections
		{
			self.jump_rejections += 1;
			return Err(Reason::ImpossibleJump);
		}

		(self.reference, self.jump_rejections) = (Some(*fix), 0);

		Ok(())
	}

	fn jumped(&self, from: &Fix, to: &Fix) -> bool {
		let moved = meters(from.point, to.point) - from.accuracy - to.accuracy;

		moved > self.limits.speed * (to.at - from.at)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::geometry::moved;

	const RECEIVED: f64 = 1_794_261_601.0;
	const START: f64 = 1_794_261_600.0;
	const ORIGIN: Point = Point { latitude: 40.7608, longitude: -111.891 };

	fn valid() -> Report {
		let (at, received, point, activity) =
			(RECEIVED - 1.0, RECEIVED, ORIGIN, "in_vehicle".to_string());
		let (accuracy, speed, speed_accuracy, heading, heading_accuracy) =
			(5.0, 8.2, 1.0, 90.0, 10.0);
		let (sample, simulated) = (false, false);

		Report {
			at,
			received,
			point,
			accuracy,
			speed,
			speed_accuracy,
			heading,
			heading_accuracy,
			activity,
			sample,
			simulated,
		}
	}

	fn near(after: f64, north: f64, accuracy: f64) -> Report {
		let (at, point) = (START + after, moved(ORIGIN, 0.0, north));
		let (speed, heading, activity) = (-1.0, -1.0, String::new());

		Report { at, received: at + 1.0, point, accuracy, speed, heading, activity, ..valid() }
	}

	fn kept(cleaner: &mut Cleaner, r: Report) -> Fix {
		cleaner.clean(&r).unwrap_or_else(|reason| panic!("turned away as {reason:?}, want it kept"))
	}

	fn turned_away(cleaner: &mut Cleaner, r: Report) -> Reason {
		cleaner.clean(&r).expect_err("kept, want it turned away")
	}

	fn cleaner() -> Cleaner {
		Cleaner::new(Limits::default())
	}

	#[test]
	fn a_valid_report_becomes_a_fix() {
		let fix = kept(&mut cleaner(), valid());

		assert_eq!((fix.at, fix.point, fix.accuracy), (RECEIVED - 1.0, ORIGIN, 5.0));
		assert_eq!((fix.speed, fix.speed_accuracy), (Some(8.2), Some(1.0)));
		assert_eq!(
			(fix.heading, fix.heading_accuracy, fix.activity),
			(Some(90.0), Some(10.0), Some(Activity::InVehicle))
		);
	}

	#[test]
	fn reports_that_cannot_be_true_are_turned_away() {
		let off_the_globe = Point { latitude: 91.0, longitude: 0.0 };
		let null_island = Point { latitude: 0.0, longitude: 0.0 };

		assert_eq!(turned_away(&mut cleaner(), Report { sample: true, ..valid() }), Reason::Sample);
		assert_eq!(
			turned_away(&mut cleaner(), Report { point: off_the_globe, ..valid() }),
			Reason::CoordinatesOutOfRange
		);
		assert_eq!(
			turned_away(&mut cleaner(), Report { point: null_island, ..valid() }),
			Reason::NullIsland
		);
		assert_eq!(
			turned_away(&mut cleaner(), Report { accuracy: -1.0, ..valid() }),
			Reason::AccuracyMissing
		);
		assert_eq!(
			turned_away(&mut cleaner(), Report { at: RECEIVED + 11.0, ..valid() }),
			Reason::RecordedInFuture
		);
		assert_eq!(
			turned_away(&mut cleaner(), Report { at: RECEIVED - 180.0, ..valid() }),
			Reason::Stale
		);
	}

	#[test]
	fn a_little_clock_drift_is_allowed() {
		kept(&mut cleaner(), Report { at: RECEIVED + 9.0, ..valid() });
	}

	#[test]
	fn a_wrong_part_is_cleared_and_the_rest_kept() {
		let unknown = kept(&mut cleaner(), Report { speed: -1.0, ..valid() });
		let impossible = kept(&mut cleaner(), Report { speed: 120.0, ..valid() });
		let barely_moving = kept(&mut cleaner(), Report { speed: 0.2, ..valid() });
		let full_circle = kept(&mut cleaner(), Report { heading: 360.0, ..valid() });
		let off_the_dial = kept(&mut cleaner(), Report { heading: 400.0, ..valid() });
		let no_accuracy = kept(&mut cleaner(), Report { speed_accuracy: 0.0, ..valid() });
		let teleporting =
			kept(&mut cleaner(), Report { activity: "teleporting".to_string(), ..valid() });

		assert_eq!((unknown.speed, unknown.speed_accuracy), (None, None));
		assert_eq!(impossible.speed, None);
		assert_eq!((barely_moving.heading, barely_moving.heading_accuracy), (None, None));
		assert_eq!(full_circle.heading, Some(0.0));
		assert_eq!(off_the_dial.heading, None);
		assert_eq!((no_accuracy.speed, no_accuracy.speed_accuracy), (Some(8.2), None));
		assert_eq!(teleporting.activity, Some(Activity::Unknown));
	}

	#[test]
	fn the_activity_says_how_to_match() {
		let walking = ["walking", "on_foot", "running"];
		let driving = ["in_vehicle", "still", "unknown"];

		assert!(walking.iter().all(|name| Activity::named(name).mode() == Mode::Walking));
		assert!(driving.iter().all(|name| Activity::named(name).mode() == Mode::Driving));
	}

	#[test]
	fn reports_must_arrive_newer_than_the_last() {
		let mut c = cleaner();
		kept(&mut c, near(1.0, 0.0, 5.0));

		assert_eq!(
			turned_away(&mut c, Report { received: START + 3.0, ..near(0.0, 0.0, 5.0) }),
			Reason::OutOfOrder
		);
		assert_eq!(turned_away(&mut c, near(1.0, 0.0, 5.0)), Reason::Duplicate);
		kept(&mut c, near(2.0, 0.0, 5.0));
	}

	#[test]
	fn a_phone_quiet_long_enough_is_forgotten() {
		let mut c = cleaner();
		kept(&mut c, near(60.0, 0.0, 5.0));

		let received = START + 240.0;
		kept(&mut c, Report { at: received - 90.0, received, ..near(0.0, 0.0, 5.0) });
	}

	#[test]
	fn poor_and_simulated_reports_are_turned_away() {
		let simulated = Report { simulated: true, ..near(0.0, 0.0, 5.0) };
		let allowed = Limits { simulated: true, ..Limits::default() };

		assert_eq!(turned_away(&mut cleaner(), near(0.0, 0.0, 150.0)), Reason::AccuracyTooPoor);
		assert_eq!(turned_away(&mut cleaner(), simulated.clone()), Reason::Simulated);
		kept(&mut Cleaner::new(allowed), simulated);
	}

	#[test]
	fn driving_and_movement_within_accuracy_are_believed() {
		let (mut driving, mut wobbling) = (cleaner(), cleaner());
		kept(&mut driving, near(0.0, 0.0, 5.0));
		kept(&mut driving, near(10.0, 150.0, 5.0));
		kept(&mut wobbling, near(0.0, 0.0, 30.0));
		kept(&mut wobbling, near(0.5, 55.0, 30.0));
	}

	#[test]
	fn an_impossible_jump_is_turned_away_until_it_keeps_happening() {
		let mut c = cleaner();
		kept(&mut c, near(0.0, 0.0, 5.0));

		assert_eq!(turned_away(&mut c, near(10.0, 5000.0, 5.0)), Reason::ImpossibleJump);
		kept(&mut c, near(20.0, 100.0, 5.0));

		for second in 21..24 {
			assert_eq!(
				turned_away(&mut c, near(second as f64, 5000.0, 5.0)),
				Reason::ImpossibleJump
			);
		}

		kept(&mut c, near(24.0, 5000.0, 5.0));
		kept(&mut c, near(25.0, 5010.0, 5.0));
	}
}
