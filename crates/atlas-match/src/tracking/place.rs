use std::io::Result;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Settled, Tracker};
use crate::Point;
use crate::clean::Fix;
use crate::geometry::{Plane, bearing, closest_to_origin, length, meters, short_turn, trim};
use crate::network::{Holder, Mode, Position};
use crate::smooth::Estimate;

pub(super) const STOPPED_SPEED: f64 = 1.0;

const MIN_TRAVEL: f64 = 2.0;
const MIN_STEP: f64 = 3.0;
const STOPPED_STEP: f64 = 25.0;
const BACK_STEP: f64 = 15.0;
const AHEAD_LIMIT: f64 = 300.0;
const CLEAR_LIMIT: f64 = 3000.0;
const AHEAD_SPEED: f64 = 3.0;
const CRAWL_SPEED: f64 = 1.5;
const SLOWING_RATE: f64 = 0.3;
const BRAKING_RATE: f64 = 2.0;
const SLOW_SPEED: f64 = 1.5;
const HEADING_SPEED: f64 = 3.0;
const JUNCTION_LOOK: f64 = 60.0;
const PAST_JUNCTION: f64 = 1.0;
const AT_JUNCTION_DEGREES: f64 = 45.0;
const TRACK_IDLE: f64 = 120.0;
const STOP_REACH: f64 = 15.0;
const ANYWHERE_LIMIT: f64 = 30.0;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(super) struct Last {
	pub(super) matched: Option<(Mode, Point)>,
	pub(super) now: Option<Position>,
	pub(super) travel: Option<f64>,
	pub(super) heard: Option<f64>,
	pub(super) speed: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct Placement {
	pub(super) position: Position,
	pub(super) heading: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) struct TimedSpeed {
	speed: f64,
	at: f64,
}

#[derive(Clone, Debug)]
pub struct Update {
	pub smoothed: Estimate,
	pub now: Option<Position>,
	pub placed: bool,
	pub still: bool,
	pub settled: Vec<Settled>,
	pub matched: Option<Matched>,
	pub off_road: Option<Point>,
}

#[derive(Clone, Debug)]
pub struct Matched {
	pub at: f64,
	pub position: Position,
	pub heading: Option<f64>,
	pub path: Vec<Point>,
	pub jump: bool,
	pub ahead: Vec<Point>,
	pub clear: f64,
	pub limit: f64,
	pub on_route: bool,
	pub left: f64,
	pub stops: Vec<Point>,
}

impl Tracker {
	pub fn add(&mut self, fix: &Fix) -> Result<Update> {
		let h = Holder::new(Arc::clone(&self.tiles));

		if self.last.heard.is_none_or(|heard| fix.at - heard > TRACK_IDLE) {
			(self.last, self.placed, self.headed, self.before) =
				(Last::default(), None, None, None);
			self.recent.clear();
		}

		self.keep(fix.at, fix.point);
		let smoothed = self.smooth.add(fix);
		(self.last.heard, self.last.speed) = (Some(fix.at), smoothed.speed);

		let beyond = self.beyond_junction(&h, fix.point, smoothed.speed)?;
		let mode = fix.activity.map(|activity| activity.mode()).unwrap_or(self.mode);
		let (settled, placed, still);

		if beyond || self.drifting(fix.point, fix.speed, &smoothed, mode) {
			settled = self.due(&h, smoothed.at)?;
			(placed, still) = (self.last.now.is_some(), self.last.now.is_some());
		} else {
			(settled, placed) = self.step(&h, fix, self.matching_heading(&smoothed), mode)?;
			still = false;
			self.last.matched = Some((mode, fix.point));
		}

		let matched = self.update(&h, &smoothed, mode, &settled)?;
		self.before = Some(TimedSpeed { speed: smoothed.speed, at: smoothed.at });

		let off_road = self.off_road(&h, &smoothed, mode)?;
		let matched = matched.filter(|_| off_road.is_none());

		Ok(Update {
			smoothed,
			now: self.last.now.clone(),
			placed,
			still,
			settled,
			matched,
			off_road,
		})
	}

	fn drifting(&self, p: Point, reported: Option<f64>, smoothed: &Estimate, mode: Mode) -> bool {
		let Some((last_mode, last_point)) = self.last.matched else {
			return false;
		};

		if last_mode != mode {
			return false;
		}

		let moved = meters(last_point, p);
		let stopped = smoothed.speed < STOPPED_SPEED;

		if stopped && reported.is_some_and(|speed| speed < STOPPED_SPEED) {
			return true;
		}

		moved < MIN_STEP
			|| (stopped && moved < STOPPED_STEP)
			|| (moved < BACK_STEP && self.goes_back(last_point, p, smoothed))
	}

	fn goes_back(&self, from: Point, p: Point, smoothed: &Estimate) -> bool {
		trusted_heading(smoothed).or(self.headed).is_some_and(|heading| behind(from, p, heading))
	}

	fn update(
		&mut self,
		h: &Holder,
		smoothed: &Estimate,
		mode: Mode,
		settled: &[Settled],
	) -> Result<Option<Matched>> {
		let Some(latest) = settled.last() else {
			return Ok(None);
		};

		let (path, jump) = joined(settled);
		let heading = self.road_heading(smoothed, latest.bearing, &path);
		let rolling = self.rolling(smoothed);
		let (position, path) =
			self.stop_line(h, latest, heading, path, rolling || smoothed.speed >= AHEAD_SPEED)?;

		self.placed = Some(Placement { position: position.clone(), heading });

		let on_route =
			self.route.as_mut().is_some_and(|route| route.place(position.point, heading));
		let fresh = self.route.as_ref().filter(|route| on_route && route.fresh());
		let mut clear = self.ahead_of(h, &position, heading, rolling)?;
		let mut ahead = fresh.map_or_else(|| clear.clone(), |route| route.onwards(AHEAD_LIMIT));

		if stops_anywhere(&position) {
			(clear, ahead) = (Vec::new(), trim(&ahead, ANYWHERE_LIMIT));
		}

		let stops = fresh.map_or_else(Vec::new, |route| route.stops_onwards(AHEAD_LIMIT));
		let left = self.route.as_ref().filter(|_| on_route).map_or(0.0, |route| route.left());
		let (limit, clear) = (mode.speed(&position.road) / 3.6, length(&clear));

		Ok(Some(Matched {
			at: latest.at,
			position,
			heading,
			path,
			jump,
			ahead,
			clear,
			limit,
			on_route,
			left,
			stops,
		}))
	}

	fn stop_line(
		&self,
		h: &Holder,
		s: &Settled,
		heading: Option<f64>,
		path: Vec<Point>,
		moving: bool,
	) -> Result<(Position, Vec<Point>)> {
		let mut p = s.position.clone();

		let Some(heading) = heading.filter(|_| !moving && path.len() >= 2) else {
			return Ok((p, path));
		};

		let tile = h.needed(p.tile)?;
		let road = tile.segment(p.segment);
		let forward = short_turn(heading - s.bearing).abs() < 90.0;

		let (back, end, junction) = if forward {
			(p.fraction * road.meters, 0.0, tile.junction(road.from as usize))
		} else {
			(
				(1.0 - p.fraction) * road.meters,
				1.0,
				h.needed(road.to_tile)?.junction(road.to as usize),
			)
		};

		if back > STOP_REACH || back >= length(&path) {
			return Ok((p, path));
		}

		(p.fraction, p.point) = (end, junction);

		Ok((p, shortened(path, back, junction)))
	}

	fn ahead_of(
		&self,
		h: &Holder,
		at: &Position,
		heading: Option<f64>,
		rolling: bool,
	) -> Result<Vec<Point>> {
		match heading {
			Some(heading) if rolling => h.ahead(at, heading, self.mode, CLEAR_LIMIT, false),
			_ => Ok(Vec::new()),
		}
	}

	fn rolling(&self, smoothed: &Estimate) -> bool {
		let compared = self.before.filter(|before| smoothed.at - before.at > 0.0);
		let floor =
			|rate: f64| compared.map(|before| before.speed - rate * (smoothed.at - before.at));

		if floor(BRAKING_RATE).is_some_and(|floor| smoothed.speed < floor) {
			return false;
		}

		smoothed.speed >= AHEAD_SPEED
			|| (smoothed.speed >= CRAWL_SPEED
				&& floor(SLOWING_RATE).is_some_and(|floor| smoothed.speed >= floor))
	}

	fn matching_heading(&self, smoothed: &Estimate) -> Option<f64> {
		let trusted = trusted_heading(smoothed);

		if trusted.is_some() || smoothed.speed < STOPPED_SPEED {
			return trusted;
		}

		self.placed.as_ref().and_then(|placed| placed.heading)
	}

	fn road_heading(&mut self, smoothed: &Estimate, bearing: f64, path: &[Point]) -> Option<f64> {
		let travel = travelled(path).or(trusted_heading(smoothed)).or(self.headed)?;
		self.headed = Some(along_road(bearing, travel));

		self.headed
	}

	fn beyond_junction(&self, h: &Holder, p: Point, speed: f64) -> Result<bool> {
		let Some(placed) = self.placed.as_ref().filter(|_| speed < SLOW_SPEED) else {
			return Ok(false);
		};

		let Some(heading) = placed.heading else {
			return Ok(false);
		};

		let from = placed.position.point;
		let ahead = h.ahead(&placed.position, heading, self.mode, JUNCTION_LOOK, false)?;

		if ahead.len() < 2 {
			return Ok(false);
		}

		if at_junction(&ahead, heading) {
			return Ok(meters(from, p) > PAST_JUNCTION && !behind(from, p, heading));
		}

		if length(&ahead) >= JUNCTION_LOOK - 1.0 {
			return Ok(false);
		}

		let (along, _) = along_path(&ahead, p);

		Ok(along >= length(&ahead) - 0.5 && meters(ahead[ahead.len() - 1], p) > PAST_JUNCTION)
	}
}

fn stops_anywhere(at: &Position) -> bool {
	use crate::network::Class;

	matches!(at.road.class, Class::Service | Class::LivingStreet)
}

fn shortened(mut path: Vec<Point>, mut back: f64, end: Point) -> Vec<Point> {
	while path.len() > 1 && back > 0.0 {
		back -= meters(path[path.len() - 2], path[path.len() - 1]);
		path.pop();
	}

	path.push(end);

	path
}

fn joined(settled: &[Settled]) -> (Vec<Point>, bool) {
	let (mut path, mut jump) = (Vec::new(), false);

	for s in settled {
		if s.jump {
			(path, jump) = (vec![s.position.point], true);
		} else if !path.is_empty() && !s.path.is_empty() {
			path.extend_from_slice(&s.path[1..]);
		} else {
			path.extend_from_slice(&s.path);
		}
	}

	(path, jump)
}

fn trusted_heading(smoothed: &Estimate) -> Option<f64> {
	smoothed.heading.filter(|_| smoothed.speed >= HEADING_SPEED)
}

fn travelled(path: &[Point]) -> Option<f64> {
	let end = *path.last()?;

	(0..path.len() - 1)
		.rev()
		.map(|i| path[i])
		.find(|a| meters(*a, end) >= MIN_TRAVEL)
		.map(|a| bearing(a, end))
}

fn along_road(bearing: f64, travel: f64) -> f64 {
	if short_turn(bearing - travel).abs() > 90.0 { (bearing + 180.0) % 360.0 } else { bearing }
}

fn at_junction(ahead: &[Point], heading: f64) -> bool {
	let Some(away) = ahead[1..].iter().find(|p| meters(ahead[0], **p) >= 1.0) else {
		return false;
	};

	short_turn(bearing(ahead[0], *away) - heading).abs() > AT_JUNCTION_DEGREES
}

fn behind(from: Point, p: Point, heading: f64) -> bool {
	short_turn(bearing(from, p) - heading).abs() > 90.0
}

fn along_path(path: &[Point], p: Point) -> (f64, f64) {
	let flat = Plane::new(p);
	let (mut along, mut off, mut walked) = (0.0, f64::INFINITY, 0.0);

	for pair in path.windows(2) {
		let (a, b) = (flat.flat(pair[0]), flat.flat(pair[1]));
		let piece = (b.0 - a.0).hypot(b.1 - a.1);
		let (x, y, share) = closest_to_origin(a, b);

		if x.hypot(y) < off {
			(along, off) = (walked + share * piece, x.hypot(y));
		}

		walked += piece;
	}

	(along, off)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::network::Candidate;
	use crate::testmap::{self, LADDER_A, TRACE_START, ladder_at};
	use crate::tracking::tests::{along_elm, moving, report, spot, tee, tee_at, tee_j, tracker_on};

	fn estimate(speed: f64, heading: Option<f64>) -> Estimate {
		Estimate { at: TRACE_START, point: LADDER_A, uncertainty: 0.0, speed, heading }
	}

	fn kept_at() -> Tracker {
		let mut tracker = tracker_on(testmap::ladder(), Mode::Driving);
		tracker.last.matched = Some((Mode::Driving, LADDER_A));

		tracker
	}

	fn at(latitude: f64, longitude: f64) -> Point {
		Point { latitude, longitude }
	}

	fn still(tracker: &mut Tracker, fix: &Fix) -> Update {
		let update = tracker.add(fix).unwrap();
		assert!(update.placed, "{update:?}");

		update
	}

	#[test]
	fn the_heading_follows_the_road_the_way_travelled() {
		assert_eq!(along_road(90.0, 80.0), 90.0);
		assert_eq!(along_road(90.0, 260.0), 270.0);
	}

	#[test]
	fn travelled_is_the_last_step_that_counts() {
		let path = [at(40.76, -111.9), at(40.76, -111.899), at(40.76, -111.89999999)];

		assert!((travelled(&path[..2]).unwrap() - 90.0).abs() <= 1.0);
		assert!((travelled(&path).unwrap() - 270.0).abs() <= 1.0);
		assert!(travelled(&path[..1]).is_none());
	}

	#[test]
	fn the_heading_holds_while_stopped_and_is_unknown_until_moving() {
		let mut tracker = tracker_on(testmap::ladder(), Mode::Driving);
		let path = [at(40.76, -111.9), at(40.76, -111.899)];

		assert!(tracker.road_heading(&estimate(0.0, None), 90.0, &[]).is_none());
		assert_eq!(tracker.road_heading(&estimate(0.0, None), 270.0, &path), Some(90.0));
		assert_eq!(tracker.road_heading(&estimate(0.0, None), 270.0, &[]), Some(90.0));
	}

	#[test]
	fn joined_carries_on_and_starts_again_at_a_jump() {
		let point = |latitude| at(latitude, 0.0);
		let (a, b, c, d) = (point(1.0), point(2.0), point(3.0), point(9.0));
		let h = Holder::new(testmap::ladder());
		let road = spot(&h, at(40.7505, -111.85), Mode::Driving);
		let on = |p: Point| Candidate {
			position: Position { point: p, ..road.position.clone() },
			bearing: 0.0,
		};

		let mut settled = vec![
			Settled::moved(0.0, &on(b), vec![a, b], 0.0),
			Settled::moved(0.0, &on(c), vec![b, c], 0.0),
		];
		assert_eq!(joined(&settled), (vec![a, b, c], false));

		settled.push(Settled::jumped(0.0, &on(d)));
		assert_eq!(joined(&settled), (vec![d], true));
	}

	#[test]
	fn drifting_positions_are_not_matched() {
		let tracker = kept_at();

		for (meters, speed, drifting) in
			[(2.0, 10.0, true), (5.0, 10.0, false), (15.0, 0.3, true), (30.0, 0.3, false)]
		{
			let got = tracker.drifting(
				ladder_at(0.0, meters),
				None,
				&estimate(speed, None),
				Mode::Driving,
			);
			assert_eq!(got, drifting, "{meters} m on at {speed} m/s");
		}

		assert!(
			!tracker.drifting(LADDER_A, None, &estimate(0.0, None), Mode::Walking),
			"on foot after driving, want it matched afresh"
		);

		let fresh = tracker_on(testmap::ladder(), Mode::Driving);
		assert!(
			!fresh.drifting(LADDER_A, None, &estimate(0.0, None), Mode::Driving),
			"a first report, want it matched"
		);
	}

	#[test]
	fn drifting_backwards_is_not_matched() {
		let mut tracker = kept_at();
		tracker.headed = Some(0.0);

		assert!(tracker.drifting(ladder_at(0.0, -8.0), None, &estimate(5.0, None), Mode::Driving));
		assert!(!tracker.drifting(ladder_at(0.0, 8.0), None, &estimate(5.0, None), Mode::Driving));
		assert!(
			!tracker.drifting(ladder_at(0.0, -20.0), None, &estimate(5.0, None), Mode::Driving),
			"that's turning round"
		);
	}

	#[test]
	fn turning_is_not_drifting_backwards() {
		let mut tracker = kept_at();
		tracker.headed = Some(90.0);

		assert!(!tracker.drifting(
			ladder_at(0.0, -8.0),
			None,
			&estimate(5.0, Some(180.0)),
			Mode::Driving
		));
	}

	#[test]
	fn no_road_ahead_while_barely_moving() {
		let tracker = tracker_on(tee(), Mode::Driving);
		let h = Holder::new(tee());
		let from = spot(&h, tee_at(-50.0, 0.0), Mode::Driving).position;

		assert!(tracker.ahead_of(&h, &from, Some(90.0), false).unwrap().is_empty());
		assert!(tracker.ahead_of(&h, &from, None, true).unwrap().is_empty());

		let ahead = tracker.ahead_of(&h, &from, Some(90.0), true).unwrap();
		assert!(meters(ahead[ahead.len() - 1], tee_j()) <= 1.0, "{ahead:?}");
	}

	#[test]
	fn rolling_at_a_crawl_but_not_when_braking() {
		let mut tracker = tracker_on(tee(), Mode::Driving);
		let later = |speed| Estimate { at: TRACE_START + 1.0, ..estimate(speed, None) };

		assert!(
			!tracker.rolling(&estimate(2.0, None)),
			"2 m/s with nothing before it could be braking"
		);
		assert!(tracker.rolling(&estimate(3.5, None)));

		tracker.before = Some(TimedSpeed { speed: 2.2, at: TRACE_START });
		assert!(tracker.rolling(&later(2.1)), "that's crawling through a car park");
		assert!(!tracker.rolling(&later(1.6)), "that's braking");
	}

	#[test]
	fn at_a_junction_when_the_road_ahead_sets_off_sideways() {
		let east = [LADDER_A, ladder_at(20.0, 0.0)];

		assert!(at_junction(&east, 0.0));
		assert!(!at_junction(&east, 80.0));
	}

	#[test]
	fn behind_is_against_the_heading() {
		assert!(
			behind(LADDER_A, ladder_at(0.0, -5.0), 0.0)
				&& !behind(LADDER_A, ladder_at(0.0, 5.0), 0.0)
		);
	}

	#[test]
	fn no_junction_rule_when_unplaced() {
		let tracker = tracker_on(tee(), Mode::Driving);

		assert!(!tracker.beyond_junction(&Holder::new(tee()), tee_at(0.0, 10.0), 1.0).unwrap());
	}

	#[test]
	fn a_slow_phone_is_not_put_past_the_intersection_it_is_coming_up_to() {
		let mut tracker = tracker_on(tee(), Mode::Driving);
		let mut update = None;

		for (i, east) in
			[-90.0, -75.0, -60.0, -45.0, -30.0, -20.0, -14.0, -11.0, -10.0].into_iter().enumerate()
		{
			let speed = (15.0 - 2.0 * i as f64).max(0.2);
			update = Some(tracker.add(&moving(tee_at(east, 0.0), speed, i as f64)).unwrap());
		}

		let placed = tracker.placed.clone().expect("settled");
		assert!(
			placed.position.road.name == "Main" && (placed.heading.unwrap() - 90.0).abs() <= 1.0,
			"{placed:?}"
		);

		let update = update.unwrap();
		assert!(update.now.unwrap().road.name == "Main" && update.still);

		let h = Holder::new(tee());
		let cases = [
			(tee_at(2.0, 30.0), 1.2, true, "up the side street while crawling"),
			(tee_at(10.0, 0.0), 1.2, true, "straight on past the intersection while crawling"),
			(tee_at(-5.0, 0.0), 1.2, false, "still short of the intersection"),
			(
				tee_at(2.0, 30.0),
				2.0,
				false,
				"up the side street, but moving fast enough to believe",
			),
		];

		for (p, speed, beyond, why) in cases {
			assert_eq!(tracker.beyond_junction(&h, p, speed).unwrap(), beyond, "{why}");
		}
	}

	#[test]
	fn settling_gives_the_heading_path_and_road_ahead() {
		let mut tracker = tracker_on(tee(), Mode::Driving);
		let mut update = None;

		for (i, east) in [-90.0, -75.0, -60.0, -45.0].into_iter().enumerate() {
			update = Some(tracker.add(&moving(tee_at(east, 0.0), 15.0, i as f64)).unwrap());
		}

		let matched = update.unwrap().matched.expect("decided");
		assert!(
			!matched.jump
				&& matched.position.road.name == "Main"
				&& (matched.heading.unwrap() - 90.0).abs() <= 1.0
		);
		assert!(
			(length(&matched.path) - 15.0).abs() <= 1.0
				&& meters(matched.path[matched.path.len() - 1], tee_at(-45.0, 0.0)) <= 1.0
		);

		let ahead = &matched.ahead;
		assert!(
			ahead.len() >= 2
				&& meters(ahead[0], tee_at(-45.0, 0.0)) <= 1.0
				&& meters(ahead[ahead.len() - 1], tee_j()) <= 1.0
		);
		assert!(
			(matched.clear - 45.0).abs() <= 1.0
				&& (matched.limit - Mode::Driving.speed(&matched.position.road) / 3.6).abs()
					<= 0.01
		);
	}

	#[test]
	fn a_long_silence_forgets_the_phone() {
		let mut tracker = tracker_on(tee(), Mode::Driving);

		for (i, east) in [-90.0, -75.0, -60.0].into_iter().enumerate() {
			tracker.add(&moving(tee_at(east, 0.0), 15.0, i as f64)).unwrap();
		}

		let back = tracker.add(&moving(tee_at(-60.0, 0.0), 0.0, 2.0 + TRACK_IDLE + 1.0)).unwrap();
		assert!(
			!back.still && back.placed && back.matched.as_ref().is_some_and(|m| m.jump),
			"{back:?}"
		);
	}

	#[test]
	fn drift_while_stopped_does_not_move_the_phone() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Walking);
		let arrived =
			still(&mut tracker, &Fix { speed: Some(4.0), ..report(along_elm(0.008), 0.0) });
		assert!(!arrived.still && arrived.now.as_ref().unwrap().road.name == "Elm Street");

		let wanders = [(2.0, 6.0), (0.0, 12.0), (-3.0, 15.0), (1.0, 9.0)];
		for (i, (east, north)) in wanders.into_iter().enumerate() {
			let drift = Fix {
				speed: Some(0.2),
				..report(crate::geometry::moved(testmap::ELM_START, east, north), 1.0 + i as f64)
			};
			let update = still(&mut tracker, &drift);

			assert!(update.still && update.now == arrived.now, "drift {i}: {update:?}");
		}

		let off = still(&mut tracker, &Fix { speed: Some(4.0), ..report(along_elm(0.03), 6.0) });
		assert!(!off.still && meters(off.now.unwrap().point, along_elm(0.03)) <= 1.0);
	}

	#[test]
	fn small_steps_and_steps_back_are_drift() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);

		for (i, share) in [0.5, 0.52, 0.54].into_iter().enumerate() {
			assert!(
				!still(&mut tracker, &report(along_elm(share), i as f64)).still,
				"report {i} of a steady drive"
			);
		}

		assert!(
			still(&mut tracker, &report(along_elm(0.542), 3.0)).still,
			"a step of 2 m was matched"
		);
		assert!(
			still(&mut tracker, &report(along_elm(0.53), 4.0)).still,
			"a step back was matched"
		);

		let on = still(&mut tracker, &report(along_elm(0.56), 5.0));
		assert!(!on.still && meters(on.now.unwrap().point, along_elm(0.56)) <= 1.0);
	}

	#[test]
	fn drift_keeps_a_long_stop_from_looking_like_silence() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		still(&mut tracker, &report(along_elm(0.5), 0.0));
		still(&mut tracker, &report(along_elm(0.52), 1.0));

		for second in 2..90 {
			let waiting = Fix {
				speed: Some(0.0),
				..report(crate::geometry::moved(along_elm(0.52), 1.0, 1.0), second as f64)
			};
			assert!(still(&mut tracker, &waiting).still, "second {second} of the stop was matched");
		}

		let update = tracker.add(&report(along_elm(0.54), 90.0)).unwrap();
		assert!(
			update.settled.iter().all(|s| !s.jump),
			"driving on after a long stop broke the chain"
		);

		let rest = tracker.finish().unwrap();
		assert!(rest.last().is_none_or(|s| !s.jump), "{rest:?}");
	}
}
