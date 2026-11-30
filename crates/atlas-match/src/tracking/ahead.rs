use std::io::Result;
use std::sync::Arc;

use atlas_reader::tile::Segment;

use super::Tracker;
use super::place::STOPPED_SPEED;
use crate::Point;
use crate::geometry::{bearing_at, join, length, short_turn, trim};
use crate::network::{Holder, Mode, Position};
use crate::rules::{Leg, STRAIGHT_ON};

const MAX_AHEAD_ROADS: usize = 64;
const PREDICT_LIMIT: f64 = 300.0;
const SHORT_ROAD: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prediction {
	pub at: f64,
	pub point: Point,
	pub moved: f64,
}

impl Tracker {
	pub fn predict(&self, at: f64) -> Result<Option<Prediction>> {
		let (Some(now), Some(heard)) = (&self.last.now, self.last.heard) else {
			return Ok(None);
		};

		let held = Prediction { at, point: now.point, moved: 0.0 };
		let distance = (self.last.speed * (at - heard)).min(PREDICT_LIMIT);

		let Some(travel) =
			self.last.travel.filter(|_| distance > 0.0 && self.last.speed >= STOPPED_SPEED)
		else {
			return Ok(Some(held));
		};

		let h = Holder::new(Arc::clone(&self.tiles));
		let road = h.ahead(now, travel, self.mode, distance, true)?;

		match road.last() {
			Some(end) => Ok(Some(Prediction { at, point: *end, moved: length(&road) })),
			None => Ok(Some(held)),
		}
	}
}

impl Holder {
	pub(super) fn ahead(
		&self,
		from: &Position,
		travel: f64,
		mode: Mode,
		limit: f64,
		through: bool,
	) -> Result<Vec<Point>> {
		let tile = self.needed(from.tile)?;
		let mut by = tile.segment(from.segment);
		let mut shape = self.shape(&tile, from.segment)?;

		let against = short_turn(bearing_at(&shape, from.fraction) - travel).abs() > 90.0;
		if !mode.may(&by, against) {
			return Ok(Vec::new());
		}

		let to = if against { 0.0 } else { 1.0 };
		let mut on = Leg { from: from.fraction, to, ..Leg::on(from.tile, from.segment, against) };
		let mut road = on.line(&shape);

		for _ in 0..MAX_AHEAD_ROADS {
			if length(&road) >= limit {
				break;
			}

			let Some(next) = self.way_on(on, &by, mode, through)? else {
				break;
			};

			(by, shape) = self.laid(next)?;
			on = next;
			join(&mut road, &on.line(&shape));
		}

		Ok(trim(&road, limit))
	}

	fn laid(&self, leg: Leg) -> Result<(Segment, Vec<Point>)> {
		let tile = self.needed(leg.tile)?;

		Ok((tile.segment(leg.segment), self.shape(&tile, leg.segment)?))
	}

	fn way_on(&self, arrived: Leg, by: &Segment, mode: Mode, through: bool) -> Result<Option<Leg>> {
		let (id, junction) = arrived.end(by);
		let meeting = self.needed(id)?;
		let (mut ways, mut turns) = (Vec::new(), Vec::new());

		for link in meeting.links(junction) {
			let next = Leg::whole(link.tile, link.segment as usize, link.ends);
			let onto = self.needed(link.tile)?.segment(next.segment);
			let back = link.tile == arrived.tile && next.segment == arrived.segment;

			if (back && by.meters >= SHORT_ROAD)
				|| !mode.may(&onto, link.ends)
				|| mode.banned(&meeting, junction, arrived, next)
			{
				continue;
			}

			ways.push(next);
			turns.push(short_turn(next.heading(&onto, false) - arrived.heading(by, true)).abs());
		}

		match pick_way(&turns, through) {
			Some(chosen) if ways[chosen].key() != arrived.key() => Ok(Some(ways[chosen])),
			_ => Ok(None),
		}
	}
}

fn pick_way(turns: &[f64], through: bool) -> Option<usize> {
	if turns.len() == 1 {
		return Some(0);
	}

	let straight: Vec<usize> = (0..turns.len()).filter(|i| turns[*i] < STRAIGHT_ON).collect();

	match straight[..] {
		[only] if through => Some(only),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::geometry::{between, meters};
	use crate::testmap::{
		self, ELM_BEND, ELM_END, ELM_START, OAK_END, TEST_FOOTWAY_CENTIMETERS,
		TEST_STREET_CENTIMETERS,
	};
	use crate::tracking::tests::{
		along_elm, drive_elm, off_line, report, spot, tee, tee_at, tee_j, tracker_on,
	};

	#[test]
	fn the_road_ahead_runs_the_way_the_phone_is_going() {
		let h = Holder::new(testmap::elm());
		let from = spot(&h, along_elm(0.5), Mode::Walking).position;

		let east = h.ahead(&from, 84.0, Mode::Walking, 100.0, false).unwrap();
		assert!(
			(length(&east) - 100.0).abs() <= 0.5 && meters(east[0], along_elm(0.5)) <= 0.5,
			"{east:?}"
		);

		let end = east[east.len() - 1];
		assert!(meters(end, along_elm(0.5)) >= 99.0 && end.longitude >= along_elm(0.5).longitude);

		let west = h.ahead(&from, 264.0, Mode::Walking, 100.0, false).unwrap();
		assert!(
			(length(&west) - 100.0).abs() <= 0.5
				&& west[west.len() - 1].longitude <= along_elm(0.5).longitude
		);

		assert!(h.ahead(&from, 264.0, Mode::Driving, 100.0, false).unwrap().is_empty());
	}

	#[test]
	fn the_road_ahead_takes_the_only_way_on_and_stops_at_a_dead_end() {
		let h = Holder::new(testmap::elm());
		let street = TEST_STREET_CENTIMETERS as f64 / 100.0;
		let from =
			spot(&h, between(ELM_BEND, ELM_END, 1.0 - 200.0 / street), Mode::Driving).position;

		let on = h.ahead(&from, 96.0, Mode::Driving, 300.0, false).unwrap();
		let end = on[on.len() - 1];
		assert!((length(&on) - 300.0).abs() <= 1.0, "{:.1} m long", length(&on));
		assert!(
			off_line(end, &[ELM_END, OAK_END]) <= 0.5
				&& (meters(end, ELM_END) - 200.0).abs() <= 2.0
		);

		let whole = h.ahead(&from, 96.0, Mode::Driving, 5000.0, false).unwrap();
		let want = 100.0 + TEST_FOOTWAY_CENTIMETERS as f64 / 100.0;
		assert!((length(&whole) - want).abs() <= 2.0, "to the dead end: {:.1} m", length(&whole));
	}

	#[test]
	fn at_an_intersection_the_way_on_is_the_only_one_or_straight_through() {
		let cases: [(&[f64], bool, Option<usize>); 6] = [
			(&[], true, None),
			(&[80.0], false, Some(0)),
			(&[90.0, 5.0, 270.0], false, None),
			(&[90.0, 5.0, 270.0], true, Some(1)),
			(&[90.0, 100.0], true, None),
			(&[10.0, 20.0], true, None),
		];

		for (turns, through, want) in cases {
			assert_eq!(pick_way(turns, through), want, "turns {turns:?}, through = {through}");
		}
	}

	#[test]
	fn ahead_stops_at_the_first_choice() {
		let h = Holder::new(tee());
		let ahead = h
			.ahead(
				&spot(&h, tee_at(-50.0, 0.0), Mode::Driving).position,
				90.0,
				Mode::Driving,
				300.0,
				false,
			)
			.unwrap();

		assert!(ahead.len() >= 2 && meters(ahead[ahead.len() - 1], tee_j()) <= 1.0, "{ahead:?}");
	}

	#[test]
	fn ahead_goes_straight_through_only_when_predicting() {
		let h = Holder::new(tee());
		let ahead = h
			.ahead(
				&spot(&h, tee_at(-50.0, 0.0), Mode::Driving).position,
				90.0,
				Mode::Driving,
				120.0,
				true,
			)
			.unwrap();

		assert!(
			(length(&ahead) - 120.0).abs() <= 1.0
				&& meters(ahead[ahead.len() - 1], tee_at(70.0, 0.0)) <= 1.0,
			"{ahead:?}"
		);
	}

	#[test]
	fn ahead_carries_on_round_a_corner_with_no_choice() {
		let h = Holder::new(testmap::ladder());
		let from =
			spot(&h, Point { latitude: 40.7515, longitude: -111.85 }, Mode::Driving).position;
		let ahead = h.ahead(&from, 0.0, Mode::Driving, 100.0, false).unwrap();

		assert!(
			testmap::passes_near(&ahead, testmap::LADDER_B) && length(&ahead) >= 99.0,
			"{ahead:?}"
		);
	}

	#[test]
	fn ahead_is_the_way_heading() {
		let h = Holder::new(testmap::ladder());
		let from =
			spot(&h, Point { latitude: 40.7515, longitude: -111.85 }, Mode::Driving).position;
		let ahead = h.ahead(&from, 180.0, Mode::Driving, 200.0, false).unwrap();

		assert!(
			testmap::passes_near(&ahead, testmap::LADDER_A)
				&& !testmap::passes_near(&ahead, testmap::LADDER_B)
		);
	}

	#[test]
	fn the_road_ahead_does_not_take_a_banned_turn() {
		let (open, banned) = (
			Holder::new(testmap::block(&[])),
			Holder::new(testmap::block(&[testmap::Ban { from: 2, via: 3, to: 0 }])),
		);

		let on = open
			.ahead(
				&spot(&open, testmap::near_d(), Mode::Driving).position,
				180.0,
				Mode::Driving,
				60.0,
				false,
			)
			.unwrap();
		assert!(
			testmap::passes_near(&on, testmap::CORNER_D) && (length(&on) - 60.0).abs() <= 1.0,
			"{on:?}"
		);

		let stopped = banned
			.ahead(
				&spot(&banned, testmap::near_d(), Mode::Driving).position,
				180.0,
				Mode::Driving,
				60.0,
				false,
			)
			.unwrap();
		assert!(
			stopped.len() >= 2 && meters(stopped[stopped.len() - 1], testmap::CORNER_D) <= 1.0,
			"{stopped:?}"
		);
	}

	#[test]
	fn predicting_carries_the_phone_on_along_its_road() {
		let (tracker, heard, now) = drive_elm(12);

		let same = tracker.predict(heard).unwrap().unwrap();
		assert!(same.point == now.point && same.moved == 0.0, "{same:?}");

		let later = tracker.predict(heard + 4.0).unwrap().unwrap();
		assert!((later.moved - 4.0 * 8.9).abs() <= 3.0, "{later:?}");
		assert!(off_line(later.point, &[ELM_START, ELM_BEND]) <= 0.5);
		assert!((meters(later.point, now.point) - later.moved).abs() <= 0.5);
	}

	#[test]
	fn predicting_follows_the_road_round_a_bend_and_no_further_than_its_limit() {
		let (tracker, heard, _) = drive_elm(12);
		let far = tracker.predict(heard + 60.0).unwrap().unwrap();

		assert!(
			(far.moved - PREDICT_LIMIT).abs() <= 1.0
				&& off_line(far.point, &[ELM_START, ELM_BEND, ELM_END]) <= 0.5,
			"{far:?}"
		);
	}

	#[test]
	fn predicting_leaves_a_stopped_phone_where_it_is() {
		let (mut tracker, heard, now) = drive_elm(12);

		for second in 1..=8 {
			tracker
				.add(&crate::clean::Fix {
					speed: Some(0.0),
					..report(now.point, 11.0 + second as f64)
				})
				.unwrap();
		}

		let held = tracker.predict(heard + 20.0).unwrap().unwrap();
		assert!(held.moved == 0.0 && held.point == now.point, "{held:?}");
	}

	#[test]
	fn there_is_nothing_to_predict_before_the_first_report() {
		assert!(
			tracker_on(testmap::elm(), Mode::Driving)
				.predict(testmap::TRACK_START)
				.unwrap()
				.is_none()
		);
	}

	#[test]
	fn predicting_after_a_turn_goes_on_along_the_new_road() {
		use crate::tracking::tests::moving;

		let mut tracker = tracker_on(tee(), Mode::Driving);
		let mut trace = [
			moving(tee_at(-80.0, 0.0), 10.0, 0.0),
			moving(tee_at(-40.0, 0.0), 10.0, 4.0),
			moving(tee_at(0.0, 30.0), 10.0, 8.0),
		];
		trace[2].heading = Some(0.0);

		trace.iter().for_each(|fix| _ = tracker.add(fix).unwrap());

		let on = tracker.predict(trace[2].at + 3.0).unwrap().unwrap();
		let (east, north) = crate::geometry::Plane::new(tee_j()).flat(on.point);

		assert!(on.moved >= 15.0, "{on:?}");
		assert!(
			east.abs() <= 1.0 && north >= 45.0,
			"predicted {east:.1} m east and {north:.1} m north of the intersection"
		);
	}
}
