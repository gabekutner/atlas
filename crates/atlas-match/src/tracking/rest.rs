use std::io::Result;

use serde::{Deserialize, Serialize};

use super::Tracker;
use crate::Point;
use crate::geometry::meters;
use crate::network::{Holder, Mode};
use crate::smooth::Estimate;

const REST_WINDOW: f64 = 30.0;
const REST_SPAN: f64 = 10.0;
const REST_SPREAD: f64 = 12.0;
const OFF_ROAD_REACH: f64 = 15.0;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct TimedPoint {
	at: f64,
	point: Point,
}

impl Tracker {
	pub(super) fn keep(&mut self, at: f64, point: Point) {
		self.recent.retain(|r| at - r.at <= REST_WINDOW);
		self.recent.push(TimedPoint { at, point });
	}

	fn resting(&self) -> Option<Point> {
		let (first, last) = (self.recent.first()?, self.recent.last()?);

		if self.recent.len() < 2 || last.at - first.at < REST_SPAN {
			return None;
		}

		let count = self.recent.len() as f64;
		let latitude = self.recent.iter().map(|r| r.point.latitude).sum::<f64>() / count;
		let longitude = self.recent.iter().map(|r| r.point.longitude).sum::<f64>() / count;
		let spot = Point { latitude, longitude };

		self.recent.iter().all(|r| meters(spot, r.point) <= REST_SPREAD).then_some(spot)
	}

	pub(super) fn off_road(
		&self,
		h: &Holder,
		smoothed: &Estimate,
		mode: Mode,
	) -> Result<Option<Point>> {
		let Some(spot) = self.resting() else {
			return Ok(None);
		};

		let reach = OFF_ROAD_REACH.max(smoothed.uncertainty);
		let nearest = h.nearest(spot, mode)?;

		Ok(nearest.is_none_or(|road| road.distance > reach).then_some(spot))
	}
}

#[cfg(test)]
mod tests {
	use crate::Point;
	use crate::clean::Fix;
	use crate::geometry::{length, meters, moved};
	use crate::network::{Class, Mode};
	use crate::testmap::{self, Street};
	use crate::tracking::Update;
	use crate::tracking::tests::{moving, tee, tee_at, tee_j, tracker_on};

	fn rest_at(tiles: std::sync::Arc<atlas_reader::Tiles>, spot: Point) -> Update {
		let mut tracker = tracker_on(tiles, Mode::Driving);
		let mut update = None;

		for (i, east) in [-90.0, -75.0, -60.0, -45.0].into_iter().enumerate() {
			update = Some(tracker.add(&moving(tee_at(east, 0.0), 15.0, i as f64)).unwrap());
		}

		let wobbles = [
			(0.0, 0.0),
			(3.0, 1.0),
			(-2.0, 3.0),
			(1.0, -3.0),
			(-3.0, -1.0),
			(2.0, 2.0),
			(0.0, -2.0),
			(-1.0, 1.0),
			(3.0, -2.0),
			(-2.0, 0.0),
			(1.0, 3.0),
		];

		for (i, (east, north)) in wobbles.into_iter().enumerate() {
			let at = testmap::TRACE_START + 10.0 + 4.0 * i as f64;
			let standing = Fix { speed: Some(0.0), ..Fix::new(at, moved(spot, east, north), 5.0) };

			update = Some(tracker.add(&standing).unwrap());
		}

		update.unwrap()
	}

	#[test]
	fn a_phone_resting_off_every_road_is_where_its_reports_are() {
		let spot = tee_at(-30.0, 40.0);
		let update = rest_at(tee(), spot);
		let found = update.off_road.expect("off road");

		assert!(meters(found, spot) <= 3.0 && update.matched.is_none(), "{update:?}");
	}

	#[test]
	fn a_phone_resting_beside_the_road_stays_on_it() {
		let update = rest_at(tee(), tee_at(-30.0, 6.0));

		assert!(update.off_road.is_none(), "put off road at {:?}", update.off_road);
	}

	#[test]
	fn little_road_onwards_is_given_along_a_service_road() {
		let lane = |from, to| Street { from, to, name: "Lane", service: true, ..Street::default() };
		let side = Street { from: 1, to: 3, name: "Side", ..Street::default() };
		let junctions = [tee_at(-100.0, 0.0), tee_j(), tee_at(100.0, 0.0), tee_at(0.0, 100.0)];
		let mut tracker = tracker_on(
			testmap::network(&junctions, &[lane(0, 1), lane(1, 2), side], &[]),
			Mode::Driving,
		);
		let mut update = None;

		for (i, east) in [-90.0, -75.0, -60.0, -45.0].into_iter().enumerate() {
			update = Some(tracker.add(&moving(tee_at(east, 0.0), 15.0, i as f64)).unwrap());
		}

		let matched = update.unwrap().matched.expect("decided");
		assert_eq!(matched.position.road.class, Class::Service);
		assert!(length(&matched.ahead) <= 30.5 && matched.clear == 0.0, "{matched:?}");
	}
}
