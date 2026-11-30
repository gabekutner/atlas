use serde::{Deserialize, Serialize};

use crate::Point;
use crate::clean::Fix;
use crate::geometry::Plane;

pub const TRACK_GAP: f64 = 30.0;
pub const TRIP_GAP: f64 = 120.0;

const ACCELERATION_NOISE: f64 = 3.0;
const INITIAL_SPEED_UNCERTAINTY: f64 = 10.0;
const DEFAULT_SPEED_ACCURACY: f64 = 2.0;
const DEFAULT_HEADING_ACCURACY: f64 = 20.0;
const MINIMUM_VELOCITY_UNCERTAINTY: f64 = 0.1;
const MIN_HEADING_SPEED: f64 = 0.5;
const FAR_FROM_ORIGIN: f64 = 10_000.0;
const RESUME_SPEED: f64 = 70.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
	pub at: f64,
	pub point: Point,
	pub uncertainty: f64,
	pub speed: f64,
	pub heading: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Smoother {
	started: bool,
	origin: Plane,
	east: Axis,
	north: Axis,
	at: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
struct Axis {
	position: f64,
	velocity: f64,
	position_variance: f64,
	covariance: f64,
	velocity_variance: f64,
}

impl Default for Smoother {
	fn default() -> Smoother {
		let origin = Plane::new(Point { latitude: 0.0, longitude: 0.0 });

		Smoother { started: false, origin, east: Axis::default(), north: Axis::default(), at: 0.0 }
	}
}

impl Smoother {
	pub fn add(&mut self, fix: &Fix) -> Estimate {
		let silent = fix.at - self.at;

		if !self.started || silent > TRIP_GAP {
			self.begin(fix, 0.0, 0.0);
		} else if silent > TRACK_GAP {
			self.resume(fix);
		} else {
			self.advance(fix.at);
			self.correct(fix);
		}

		self.estimate()
	}

	fn begin(&mut self, fix: &Fix, east: f64, north: f64) {
		let variance = position_variance(fix);
		let unknown = INITIAL_SPEED_UNCERTAINTY * INITIAL_SPEED_UNCERTAINTY;

		(self.started, self.origin, self.at) = (true, Plane::new(fix.point), fix.at);
		self.east = Axis {
			velocity: east,
			position_variance: variance,
			velocity_variance: unknown,
			..Axis::default()
		};
		self.north = Axis {
			velocity: north,
			position_variance: variance,
			velocity_variance: unknown,
			..Axis::default()
		};
		self.correct_velocity(fix);
	}

	fn resume(&mut self, fix: &Fix) {
		let from = self.origin.point(self.east.position, self.north.position);
		let (east, north) = Plane::new(fix.point).flat(from);
		let seconds = fix.at - self.at;

		if east.hypot(north) / seconds > RESUME_SPEED {
			return self.begin(fix, 0.0, 0.0);
		}

		self.begin(fix, -east / seconds, -north / seconds);
	}

	fn advance(&mut self, at: f64) {
		let seconds = at - self.at;
		if seconds <= 0.0 {
			return;
		}

		let variance = ACCELERATION_NOISE * ACCELERATION_NOISE;
		(self.east, self.north) =
			(self.east.predict(seconds, variance), self.north.predict(seconds, variance));
		self.at = at;
	}

	fn correct(&mut self, fix: &Fix) {
		let (east, north) = self.origin.flat(fix.point);
		let variance = position_variance(fix);

		self.east = self.east.correct_position(east, variance);
		self.north = self.north.correct_position(north, variance);
		self.correct_velocity(fix);
		self.reanchor();
	}

	fn correct_velocity(&mut self, fix: &Fix) {
		let Some(speed) = fix.speed else {
			return;
		};

		let speed_accuracy = known_or(fix.speed_accuracy, DEFAULT_SPEED_ACCURACY);

		let Some(heading) = fix.heading else {
			let variance = speed * speed + speed_accuracy * speed_accuracy;
			self.east = self.east.correct_velocity(0.0, variance);
			self.north = self.north.correct_velocity(0.0, variance);

			return;
		};

		let (heading, turn) = (
			heading.to_radians(),
			known_or(fix.heading_accuracy, DEFAULT_HEADING_ACCURACY).to_radians(),
		);
		let variance = (speed_accuracy * speed_accuracy + speed * speed * turn * turn)
			.max(MINIMUM_VELOCITY_UNCERTAINTY);

		self.east = self.east.correct_velocity(speed * heading.sin(), variance);
		self.north = self.north.correct_velocity(speed * heading.cos(), variance);
	}

	fn reanchor(&mut self) {
		if self.east.position.abs() < FAR_FROM_ORIGIN && self.north.position.abs() < FAR_FROM_ORIGIN
		{
			return;
		}

		self.origin = Plane::new(self.origin.point(self.east.position, self.north.position));
		(self.east.position, self.north.position) = (0.0, 0.0);
	}

	fn estimate(&self) -> Estimate {
		let speed = self.east.velocity.hypot(self.north.velocity);
		let uncertainty =
			((self.east.position_variance + self.north.position_variance) / 2.0).sqrt();
		let heading = (speed >= MIN_HEADING_SPEED)
			.then(|| (self.east.velocity.atan2(self.north.velocity).to_degrees() + 360.0) % 360.0);
		let point = self.origin.point(self.east.position, self.north.position);

		Estimate { at: self.at, point, uncertainty, speed, heading }
	}
}

fn position_variance(fix: &Fix) -> f64 {
	let accuracy = fix.accuracy.max(1.0);

	accuracy * accuracy
}

fn known_or(value: Option<f64>, fallback: f64) -> f64 {
	value.filter(|value| *value > 0.0).unwrap_or(fallback)
}

impl Axis {
	fn predict(self, seconds: f64, acceleration_variance: f64) -> Axis {
		let squared = seconds * seconds;
		let position_variance = self.position_variance
			+ 2.0 * seconds * self.covariance
			+ squared * self.velocity_variance
			+ acceleration_variance * squared * squared / 4.0;
		let covariance = self.covariance
			+ seconds * self.velocity_variance
			+ acceleration_variance * squared * seconds / 2.0;
		let velocity_variance = self.velocity_variance + acceleration_variance * squared;
		let (position, velocity) = (self.position + self.velocity * seconds, self.velocity);

		Axis { position, velocity, position_variance, covariance, velocity_variance }
	}

	fn correct_position(self, measured: f64, variance: f64) -> Axis {
		let total = self.position_variance + variance;
		let (position_gain, velocity_gain) =
			(self.position_variance / total, self.covariance / total);
		let off = measured - self.position;
		let (position, velocity) =
			(self.position + position_gain * off, self.velocity + velocity_gain * off);
		let position_variance = (1.0 - position_gain) * self.position_variance;
		let covariance = (1.0 - position_gain) * self.covariance;
		let velocity_variance = self.velocity_variance - velocity_gain * self.covariance;

		Axis { position, velocity, position_variance, covariance, velocity_variance }
	}

	fn correct_velocity(self, measured: f64, variance: f64) -> Axis {
		let total = self.velocity_variance + variance;
		let (position_gain, velocity_gain) =
			(self.covariance / total, self.velocity_variance / total);
		let off = measured - self.velocity;
		let (position, velocity) =
			(self.position + position_gain * off, self.velocity + velocity_gain * off);
		let position_variance = self.position_variance - position_gain * self.covariance;
		let covariance = (1.0 - velocity_gain) * self.covariance;
		let velocity_variance = (1.0 - velocity_gain) * self.velocity_variance;

		Axis { position, velocity, position_variance, covariance, velocity_variance }
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::geometry::{meters, moved};
	use crate::testmap::{ELM_START, TRACK_START};

	fn report(p: Point, seconds: f64) -> Fix {
		Fix::new(TRACK_START + seconds, p, 5.0)
	}

	struct Noise(u64);

	impl Noise {
		fn uniform(&mut self) -> f64 {
			self.0 ^= self.0 << 13;
			self.0 ^= self.0 >> 7;
			self.0 ^= self.0 << 17;

			(self.0 >> 11) as f64 / (1u64 << 53) as f64
		}

		fn normal(&mut self) -> f64 {
			let (a, b) = (self.uniform().max(f64::MIN_POSITIVE), self.uniform());

			(-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
		}
	}

	fn noisy(count: usize, speed: f64) -> (Vec<Fix>, Vec<Point>) {
		let mut noise = Noise(7);
		let (mut east, mut north) = (noise.normal() * 5.0, noise.normal() * 5.0);
		let (mut fixes, mut truth) = (Vec::new(), Vec::new());

		for i in 0..count {
			(east, north) = (east * 0.9 + noise.normal() * 2.2, north * 0.9 + noise.normal() * 2.2);
			let here = moved(ELM_START, speed * i as f64, 0.0);
			let heading = (speed > 0.0).then_some(90.0);

			fixes.push(Fix {
				speed: Some(speed),
				heading,
				..report(moved(here, east, north), i as f64)
			});
			truth.push(here);
		}

		(fixes, truth)
	}

	fn smooth_all(fixes: &[Fix], truth: &[Point]) -> (Estimate, f64, f64) {
		let mut smoother = Smoother::default();
		let (mut last, mut reported, mut smoothed) = (None, 0.0, 0.0);

		for (i, fix) in fixes.iter().enumerate() {
			let estimate = smoother.add(fix);

			if i >= fixes.len() / 2 {
				reported += meters(fix.point, truth[i]).powi(2);
				smoothed += meters(estimate.point, truth[i]).powi(2);
			}

			last = Some(estimate);
		}

		let half = (fixes.len() - fixes.len() / 2) as f64;

		(last.unwrap(), (reported / half).sqrt(), (smoothed / half).sqrt())
	}

	#[test]
	fn a_phone_standing_still_settles_on_one_spot() {
		let (fixes, truth) = noisy(60, 0.0);
		let (last, reported, smoothed) = smooth_all(&fixes, &truth);

		assert!(
			smoothed < reported,
			"smoothed {smoothed:.2} m off against {reported:.2} m as reported"
		);
		assert!(last.speed <= 0.5 && last.heading.is_none(), "{last:?}");
	}

	#[test]
	fn a_moving_phone_keeps_its_speed_and_heading() {
		let (fixes, truth) = noisy(60, 10.0);
		let (last, reported, smoothed) = smooth_all(&fixes, &truth);

		assert!(
			smoothed < reported,
			"smoothed {smoothed:.2} m off against {reported:.2} m as reported"
		);
		assert!(
			(last.speed - 10.0).abs() <= 1.0 && (last.heading.unwrap() - 90.0).abs() <= 10.0,
			"{last:?}"
		);
		assert!(last.uncertainty > 0.0 && last.uncertainty < 5.0, "{last:?}");
	}

	#[test]
	fn works_out_which_way_from_the_points_alone() {
		let mut smoother = Smoother::default();
		let last = (0..30)
			.map(|i| smoother.add(&report(moved(ELM_START, 10.0 * i as f64, 0.0), i as f64)))
			.last();
		let last = last.unwrap();

		assert!(
			(last.speed - 10.0).abs() <= 0.5 && (last.heading.unwrap() - 90.0).abs() <= 3.0,
			"{last:?}"
		);
	}

	#[test]
	fn takes_the_phones_word_for_its_speed() {
		let mut smoother = Smoother::default();
		let first = Fix { speed: Some(12.0), heading: Some(0.0), ..report(ELM_START, 0.0) };
		let began = smoother.add(&first);
		let heading = began.heading.unwrap();

		assert!(
			(9.0..=12.0).contains(&began.speed) && (heading <= 1.0 || heading >= 359.0),
			"{began:?}"
		);

		let second = Fix { point: moved(ELM_START, 0.0, 12.0), at: TRACK_START + 1.0, ..first };
		assert!(meters(smoother.add(&second).point, second.point) <= 2.0);
	}

	#[test]
	fn starts_afresh_after_a_long_silence() {
		let mut smoother = Smoother::default();
		(0..10).for_each(|i| {
			_ = smoother.add(&report(moved(ELM_START, 10.0 * i as f64, 0.0), i as f64))
		});

		let far = report(moved(ELM_START, 5000.0, 5000.0), 9.0 + TRACK_GAP + 1.0);
		let after = smoother.add(&far);

		assert_eq!((after.point, after.speed, after.uncertainty), (far.point, 0.0, 5.0));
	}

	#[test]
	fn comes_back_from_a_silence_at_the_speed_it_took() {
		let mut smoother = Smoother::default();
		(0..10).for_each(|i| {
			_ = smoother.add(&report(moved(ELM_START, 10.0 * i as f64, 0.0), i as f64))
		});

		let silent = TRACK_GAP + 5.0;
		let back = report(moved(ELM_START, 90.0 + 10.0 * silent, 0.0), 9.0 + silent);
		let after = smoother.add(&back);

		assert!(after.point == back.point && (after.speed - 10.0).abs() <= 0.5, "{after:?}");
	}

	#[test]
	fn survives_a_phone_that_claims_to_be_exact() {
		let mut smoother = Smoother::default();

		for i in 0..5 {
			let exact = Fix { accuracy: 0.0, ..report(moved(ELM_START, i as f64, 0.0), i as f64) };
			let got = smoother.add(&exact);

			assert!(
				!got.point.latitude.is_nan() && !got.speed.is_nan() && !got.uncertainty.is_nan(),
				"{got:?}"
			);
		}
	}

	#[test]
	fn two_reports_at_the_same_moment_meet_halfway() {
		let mut smoother = Smoother::default();
		let first = smoother.add(&report(ELM_START, 0.0));
		let again = smoother.add(&report(moved(ELM_START, 4.0, 0.0), 0.0));

		assert!(
			again.at == first.at && meters(again.point, moved(ELM_START, 2.0, 0.0)) <= 0.5,
			"{again:?}"
		);
	}
}
