mod ahead;
mod place;
mod rest;
mod route;
mod spread;
mod state;

use std::collections::BTreeSet;
use std::io::{Error, ErrorKind, Result};
use std::sync::Arc;

use atlas_reader::Tiles;
use serde::{Deserialize, Serialize};

use crate::Point;
use crate::clean::Fix;
use crate::geometry::{meters, short_turn};
use crate::network::{Candidate, Holder, Mode, Position};
use crate::rules::turn_around;
use crate::smooth::{Smoother, TRIP_GAP};

pub use ahead::Prediction;
pub use place::{Matched, Update};

const MIN_RADIUS: f64 = 25.0;
const MAX_RADIUS: f64 = 100.0;
const MIN_NOISE: f64 = 5.0;
const MAX_NOISE: f64 = 50.0;
const RADIUS_PER_NOISE: f64 = 3.0;
const DETOUR_SCALE: f64 = 5.0;
const DETOUR_ALLOW: f64 = 2.0;
const DETOUR_SLACK: f64 = 50.0;
const TOP_SPEED: f64 = 60.0;
const HEADING_SPREAD: f64 = 30.0;
const UNLIKELY: f64 = 6.0;
const SETTLE_BACK: f64 = 15.0;
const SURE: f64 = 3.0;
const SETTLE_LAG: f64 = 4.0;

pub struct Tracker {
	tiles: Arc<Tiles>,
	mode: Mode,
	steps: Vec<Step>,
	anchored: bool,
	seen: f64,
	smooth: Smoother,
	last: place::Last,
	placed: Option<place::Placement>,
	headed: Option<f64>,
	before: Option<place::TimedSpeed>,
	route: Option<route::Planned>,
	recent: Vec<rest::TimedPoint>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Step {
	point: Point,
	at: f64,
	candidates: Vec<Candidate>,
	scores: Vec<f64>,
	back: Vec<Option<usize>>,
	against: Vec<bool>,
	passed_over: Vec<Candidate>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settled {
	pub at: f64,
	pub position: Position,
	pub path: Vec<Point>,
	pub distance: f64,
	pub jump: bool,
	bearing: f64,
}

impl Tracker {
	pub fn new(tiles: Arc<Tiles>, mode: Mode) -> Result<Tracker> {
		if mode == Mode::Any {
			return Err(Error::new(
				ErrorKind::InvalidInput,
				"tracking needs a mode of Driving or Walking",
			));
		}

		let (steps, smooth, last, recent) =
			(Vec::new(), Smoother::default(), place::Last::default(), Vec::new());

		Ok(Tracker {
			tiles,
			mode,
			steps,
			anchored: false,
			seen: 0.0,
			smooth,
			last,
			placed: None,
			headed: None,
			before: None,
			route: None,
			recent,
		})
	}

	pub fn finish(&mut self) -> Result<Vec<Settled>> {
		let h = Holder::new(Arc::clone(&self.tiles));

		self.flush(&h)
	}

	fn step(
		&mut self,
		h: &Holder,
		fix: &Fix,
		way: Option<f64>,
		mode: Mode,
	) -> Result<(Vec<Settled>, bool)> {
		let sigma = fix.accuracy.clamp(MIN_NOISE, MAX_NOISE);
		let radius = (RADIUS_PER_NOISE * sigma).clamp(MIN_RADIUS, MAX_RADIUS);
		let mut settled = self.switch_to(h, mode)?;
		let candidates = h.candidates(fix.point, self.mode, radius)?;

		if candidates.is_empty() {
			settled.extend(self.due(h, fix.at)?);
			return Ok((settled, false));
		}

		let scores = candidates
			.iter()
			.map(|c| closeness(c.position.distance, sigma) + facing(c.bearing, way))
			.collect();
		settled.extend(self.carry_on(h, Step::new(fix.point, fix.at, candidates, scores), way)?);

		let latest = &self.steps[self.steps.len() - 1];
		self.last.now = Some(latest.candidates[highest(&latest.scores)].position.clone());

		Ok((settled, true))
	}

	fn switch_to(&mut self, h: &Holder, mode: Mode) -> Result<Vec<Settled>> {
		if mode == self.mode {
			return Ok(Vec::new());
		}

		let settled = self.flush(h)?;
		(self.steps, self.anchored, self.mode) = (Vec::new(), false, mode);

		Ok(settled)
	}

	fn carry_on(&mut self, h: &Holder, mut next: Step, way: Option<f64>) -> Result<Vec<Settled>> {
		if self.continues(next.at) {
			let mut joined = self.extend(h, &self.steps[self.steps.len() - 1], &mut next, way)?;

			if !joined {
				joined = self.reconsider(h, &mut next, way)?;
			}

			if joined {
				let at = next.at;
				(self.seen, self.last.travel) = (at, Some(travelling(&next)));
				self.steps.push(next);

				return self.decide(h, at, Vec::new());
			}
		}

		let settled = self.flush(h)?;
		next.back.fill(None);
		normalise(&mut next.scores);

		let at = next.at;
		(self.anchored, self.seen, self.last.travel) = (false, at, None);
		self.steps = vec![next];

		self.decide(h, at, settled)
	}

	fn due(&mut self, h: &Holder, now: f64) -> Result<Vec<Settled>> {
		if !self.steps.is_empty() && now > self.seen {
			self.seen = now;
		}

		self.decide(h, now, Vec::new())
	}

	fn continues(&self, at: f64) -> bool {
		self.steps.last().is_some_and(|last| at > last.at && at - self.seen <= TRIP_GAP)
	}

	fn extend(
		&self,
		h: &Holder,
		previous: &Step,
		next: &mut Step,
		way: Option<f64>,
	) -> Result<bool> {
		let straight = meters(previous.point, next.point);
		let limit = detour_limit(straight).min(TOP_SPEED * (next.at - previous.at) + DETOUR_SLACK);
		let mut extended = vec![f64::NEG_INFINITY; next.candidates.len()];

		for (i, from) in previous.candidates.iter().enumerate() {
			if previous.scores[i] == f64::NEG_INFINITY {
				continue;
			}

			let (distances, against) =
				h.spread(&from.position, &next.candidates, self.mode, limit)?;

			for (j, distance) in distances.into_iter().enumerate() {
				let to = &next.candidates[j];
				let distance = h.settling(&from.position, &to.position, distance, straight)?;
				let score = previous.scores[i]
					+ movement(distance, straight)
					+ arriving(to.bearing, against[j], way);

				if score > extended[j] {
					(extended[j], next.back[j], next.against[j]) = (score, Some(i), against[j]);
				}
			}
		}

		if extended[highest(&extended)] == f64::NEG_INFINITY {
			return Ok(false);
		}

		next.scores.iter_mut().zip(&extended).for_each(|(score, more)| *score += more);
		normalise(&mut next.scores);

		Ok(true)
	}

	fn reconsider(&mut self, h: &Holder, next: &mut Step, way: Option<f64>) -> Result<bool> {
		if !self.anchored || self.steps.len() != 1 || self.steps[0].passed_over.is_empty() {
			return Ok(false);
		}

		let mut anchor = self.steps[0].clone();
		anchor.candidates = std::mem::take(&mut anchor.passed_over);
		anchor.scores = anchor
			.candidates
			.iter()
			.map(|c| closeness(c.position.distance, MIN_NOISE * 2.0))
			.collect();
		anchor.back = vec![None; anchor.candidates.len()];
		normalise(&mut anchor.scores);

		if !self.extend(h, &anchor, next, way)? {
			return Ok(false);
		}

		self.steps = vec![anchor];

		Ok(true)
	}

	fn decide(&mut self, h: &Holder, now: f64, mut settled: Vec<Settled>) -> Result<Vec<Settled>> {
		if self.steps.is_empty() {
			return Ok(settled);
		}

		if let Some((agreed, chain)) = self.agreed()
			&& agreed >= self.first()
		{
			settled = self.commit(h, agreed, &chain, settled)?;
		}

		let mut due =
			(self.first()..self.steps.len()).rev().find(|k| now - self.steps[*k].at >= SETTLE_LAG);
		let last = self.steps.len() - 1;

		if last >= 1 && self.steps[last].at - self.steps[last - 1].at >= SETTLE_LAG {
			due = Some(last);
		}

		match due {
			Some(k) => self.commit(h, k, &self.best(), settled),
			None => Ok(settled),
		}
	}

	fn flush(&mut self, h: &Holder) -> Result<Vec<Settled>> {
		if self.steps.is_empty() {
			return Ok(Vec::new());
		}

		self.commit(h, self.steps.len() - 1, &self.best(), Vec::new())
	}

	fn first(&self) -> usize {
		self.anchored as usize
	}

	fn agreed(&self) -> Option<(usize, Vec<usize>)> {
		let last = self.steps.len() - 1;
		let scores = self.steps[last].scores.iter().enumerate();
		let mut alive: BTreeSet<usize> =
			scores.filter(|(_, score)| **score >= -SURE).map(|(j, _)| j).collect();

		for k in (0..=last).rev() {
			if let [only] = alive.iter().copied().collect::<Vec<_>>()[..] {
				return Some((k, self.chain_from(k, only)));
			}

			alive = alive.iter().filter_map(|j| self.steps[k].back[*j]).collect();
		}

		None
	}

	fn best(&self) -> Vec<usize> {
		let last = self.steps.len() - 1;

		self.chain_from(last, highest(&self.steps[last].scores))
	}

	fn chain_from(&self, k: usize, j: usize) -> Vec<usize> {
		let (mut chain, mut j) = (vec![0; k + 1], j);

		for k in (0..=k).rev() {
			chain[k] = j;
			j = self.steps[k].back[j].unwrap_or(0);
		}

		chain
	}

	fn commit(
		&mut self,
		h: &Holder,
		k: usize,
		chain: &[usize],
		mut settled: Vec<Settled>,
	) -> Result<Vec<Settled>> {
		for i in self.first()..=k {
			settled.push(self.settle(h, i, chain)?);
		}

		let mut rest = self.steps.split_off(k);
		let anchor = &mut rest[0];
		let chosen = anchor.candidates[chain[k]].clone();
		anchor.passed_over = std::mem::replace(&mut anchor.candidates, vec![chosen]);
		(anchor.scores, anchor.back) = (vec![0.0], vec![None]);

		if let Some(after) = rest.get_mut(1) {
			after.back = vec![Some(0); after.back.len()];
		}

		(self.steps, self.anchored) = (rest, true);

		Ok(settled)
	}

	fn settle(&self, h: &Holder, i: usize, chain: &[usize]) -> Result<Settled> {
		let step = &self.steps[i];
		let chosen = &step.candidates[chain[i]];
		let jumped = Settled::jumped(step.at, chosen);

		if i == 0 || step.back[chain[i]].is_none() {
			return Ok(jumped);
		}

		let previous = &self.steps[i - 1];
		let from = &previous.candidates[chain[i - 1]];
		let limit = detour_limit(meters(previous.point, step.point));

		if let Some((path, distance)) = h.path(&from.position, chosen, self.mode, limit)? {
			return Ok(Settled::moved(step.at, chosen, path, distance));
		}

		match h.behind(&from.position, &chosen.position)? {
			Some(back) if back <= SETTLE_BACK => {
				Ok(Settled::moved(step.at, from, vec![from.position.point; 2], 0.0))
			}
			_ => Ok(jumped),
		}
	}
}

impl Step {
	fn new(point: Point, at: f64, candidates: Vec<Candidate>, scores: Vec<f64>) -> Step {
		let (back, against) = (vec![None; candidates.len()], vec![false; candidates.len()]);

		Step { point, at, candidates, scores, back, against, passed_over: Vec::new() }
	}
}

impl Settled {
	fn jumped(at: f64, chosen: &Candidate) -> Settled {
		Settled { jump: true, ..Settled::moved(at, chosen, Vec::new(), 0.0) }
	}

	fn moved(at: f64, chosen: &Candidate, path: Vec<Point>, distance: f64) -> Settled {
		let (position, bearing) = (chosen.position.clone(), chosen.bearing);

		Settled { at, position, path, distance, jump: false, bearing }
	}
}

impl Holder {
	fn settling(&self, from: &Position, to: &Position, road: f64, straight: f64) -> Result<f64> {
		if road.is_finite() {
			return Ok(road);
		}

		match self.behind(from, to)? {
			Some(back) if back <= SETTLE_BACK => Ok(straight),
			_ => Ok(road),
		}
	}

	fn behind(&self, from: &Position, to: &Position) -> Result<Option<f64>> {
		if from.tile != to.tile || from.segment != to.segment {
			return Ok(None);
		}

		let tile = self.needed(from.tile)?;

		Ok(Some((from.fraction - to.fraction).abs() * tile.segment(from.segment).meters))
	}
}

fn travelling(step: &Step) -> f64 {
	let best = highest(&step.scores);

	(step.candidates[best].bearing + turn_around(step.against[best])) % 360.0
}

fn detour_limit(straight: f64) -> f64 {
	DETOUR_ALLOW * straight + DETOUR_SLACK
}

fn closeness(distance: f64, sigma: f64) -> f64 {
	-0.5 * (distance / sigma) * (distance / sigma)
}

fn facing(bearing: f64, way: Option<f64>) -> f64 {
	let Some(way) = way else {
		return 0.0;
	};

	let off = short_turn(bearing - way).abs();
	let off = off.min(180.0 - off);

	-0.5 * (off / HEADING_SPREAD) * (off / HEADING_SPREAD)
}

fn arriving(bearing: f64, against: bool, way: Option<f64>) -> f64 {
	let Some(way) = way else {
		return 0.0;
	};

	let off = short_turn(bearing + turn_around(against) - way).abs();

	-0.5 * (off / HEADING_SPREAD) * (off / HEADING_SPREAD)
}

fn movement(road: f64, straight: f64) -> f64 {
	if road.is_infinite() {
		return f64::NEG_INFINITY;
	}

	-(road - straight).abs() / DETOUR_SCALE
}

fn normalise(scores: &mut [f64]) {
	let top = scores[highest(scores)];

	for score in scores.iter_mut() {
		*score -= top;

		if *score < -UNLIKELY {
			*score = f64::NEG_INFINITY;
		}
	}
}

fn highest(scores: &[f64]) -> usize {
	let mut chosen = 0;

	for (i, score) in scores.iter().enumerate() {
		if *score > scores[chosen] {
			chosen = i;
		}
	}

	chosen
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::geometry::{Plane, between, closest_to_origin, length, moved};
	use crate::testmap::{
		self, ELM_BEND, ELM_END, ELM_START, OAK_END, Street, TRACE_START, TRACK_START,
	};

	pub(super) fn tracker_on(tiles: Arc<Tiles>, mode: Mode) -> Tracker {
		Tracker::new(tiles, mode).unwrap()
	}

	pub(super) fn spot(h: &Holder, p: Point, mode: Mode) -> Candidate {
		let found = h.candidates(p, mode, 50.0).unwrap();

		found.into_iter().next().unwrap_or_else(|| panic!("no road near {p:?}"))
	}

	pub(super) fn along_elm(share: f64) -> Point {
		between(ELM_START, ELM_BEND, share)
	}

	fn along_oak(share: f64) -> Point {
		between(ELM_END, OAK_END, share)
	}

	pub(super) fn report(p: Point, seconds: f64) -> Fix {
		Fix::new(TRACK_START + seconds, p, 5.0)
	}

	pub(super) fn moving(p: Point, speed: f64, seconds: f64) -> Fix {
		Fix { speed: Some(speed), heading: Some(90.0), ..Fix::new(TRACE_START + seconds, p, 5.0) }
	}

	pub(super) fn tee_j() -> Point {
		Point { latitude: 40.75, longitude: -111.85 }
	}

	pub(super) fn tee_at(east: f64, north: f64) -> Point {
		moved(tee_j(), east, north)
	}

	pub(super) fn tee() -> Arc<Tiles> {
		let junctions = [tee_at(-100.0, 0.0), tee_j(), tee_at(100.0, 0.0), tee_at(0.0, 100.0)];
		let main = |from, to| Street { from, to, name: "Main", ..Street::default() };
		let side = Street { from: 1, to: 3, name: "Side", ..Street::default() };

		testmap::network(&junctions, &[main(0, 1), main(1, 2), side], &[])
	}

	fn side_by_side() -> Arc<Tiles> {
		let junctions =
			[tee_at(-100.0, 0.0), tee_at(100.0, 0.0), tee_at(-100.0, 20.0), tee_at(100.0, 20.0)];
		let south = Street { from: 0, to: 1, name: "South", ..Street::default() };
		let north = Street { from: 2, to: 3, name: "North", ..Street::default() };

		testmap::network(&junctions, &[south, north], &[])
	}

	pub(super) fn off_line(p: Point, corners: &[Point]) -> f64 {
		let flat = Plane::new(p);
		let near = |pair: &[Point]| closest_to_origin(flat.flat(pair[0]), flat.flat(pair[1]));

		corners.windows(2).map(near).map(|(x, y, _)| x.hypot(y)).fold(f64::INFINITY, f64::min)
	}

	pub(super) fn drive_elm(reports: usize) -> (Tracker, f64, Position) {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let mut now = None;

		for i in 0..reports {
			let fix = Fix {
				speed: Some(8.9),
				heading: Some(84.0),
				..report(along_elm(0.1 + 0.01 * i as f64), i as f64)
			};
			now = tracker.add(&fix).unwrap().now;
		}

		(tracker, TRACK_START + (reports - 1) as f64, now.unwrap())
	}

	fn add_all(tracker: &mut Tracker, fixes: &[Fix]) -> Vec<Settled> {
		let mut settled: Vec<Settled> =
			fixes.iter().flat_map(|fix| tracker.add(fix).unwrap().settled).collect();
		settled.extend(tracker.finish().unwrap());

		settled
	}

	struct Matcher {
		tracker: Tracker,
		h: Holder,
	}

	impl Matcher {
		fn new(tiles: Arc<Tiles>) -> Matcher {
			Matcher {
				h: Holder::new(Arc::clone(&tiles)),
				tracker: tracker_on(tiles, Mode::Driving),
			}
		}

		fn step(&mut self, p: Point, accuracy: f64, seconds: f64) -> Vec<Settled> {
			self.heading(p, accuracy, seconds, None)
		}

		fn heading(
			&mut self,
			p: Point,
			accuracy: f64,
			seconds: f64,
			way: Option<f64>,
		) -> Vec<Settled> {
			let fix = Fix::new(TRACE_START + seconds, p, accuracy);

			self.tracker.step(&self.h, &fix, way, Mode::Driving).unwrap().0
		}

		fn due(&mut self, seconds: f64) -> Vec<Settled> {
			self.tracker.due(&self.h, TRACE_START + seconds).unwrap()
		}

		fn flush(&mut self) -> Vec<Settled> {
			self.tracker.flush(&self.h).unwrap()
		}
	}

	fn match_trace(tiles: Arc<Tiles>, trace: &[Point], way: Option<f64>) -> Vec<Settled> {
		let mut m = Matcher::new(tiles);
		let mut matches: Vec<Settled> = trace
			.iter()
			.enumerate()
			.flat_map(|(i, p)| m.heading(*p, 10.0, 2.0 * i as f64, way))
			.collect();
		matches.extend(m.flush());

		matches
	}

	fn named(s: &Settled) -> &str {
		&s.position.road.name
	}

	fn at(latitude: f64, longitude: f64) -> Point {
		Point { latitude, longitude }
	}

	#[test]
	fn the_match_stays_on_a_street_past_a_parallel_one() {
		let trace = [
			at(40.7502, -111.85001),
			at(40.7504, -111.85001),
			at(40.7506, -111.85001),
			at(40.7508, -111.84972),
			at(40.7510, -111.85001),
			at(40.7512, -111.85001),
		];
		let matches = match_trace(testmap::ladder(), &trace, None);

		assert!(
			matches.iter().all(|m| named(m) == "West"),
			"{:?}",
			matches.iter().map(named).collect::<Vec<_>>()
		);
	}

	#[test]
	fn the_nearest_road_alone_would_get_it_wrong() {
		let stray = Holder::new(testmap::ladder())
			.nearest(at(40.7508, -111.84972), Mode::Driving)
			.unwrap()
			.unwrap();

		assert_ne!(stray.road.name, "West", "the test above proves nothing");
	}

	#[test]
	fn the_match_follows_a_turn_at_a_corner() {
		let trace = [
			at(40.7514, -111.85),
			at(40.7518, -111.85),
			at(40.75201, -111.8497),
			at(40.75201, -111.84955),
		];
		let turned = &match_trace(testmap::ladder(), &trace, None)[2];

		assert!(
			named(turned) == "North" && testmap::passes_near(&turned.path, testmap::LADDER_B),
			"{turned:?}"
		);
	}

	#[test]
	fn a_lone_position_with_no_road_keeps_the_history() {
		let mut m = Matcher::new(testmap::ladder());
		let mut decided = m.step(at(40.7505, -111.85), 5.0, 0.0);
		decided.extend(m.step(at(40.7505, -111.846), 5.0, 2.0));
		decided.extend(m.step(at(40.7507, -111.85), 5.0, 3.0));
		decided.extend(m.flush());

		assert!(
			decided.len() == 2 && !decided[1].jump && decided[1].path.len() >= 2,
			"{decided:?}"
		);
	}

	#[test]
	fn a_long_gap_starts_over() {
		let mut m = Matcher::new(testmap::ladder());
		m.step(at(40.7505, -111.85), 5.0, 0.0);
		let mut decided = m.step(at(40.7507, -111.85), 5.0, 180.0);
		decided.extend(m.flush());

		assert!(decided.len() == 1 && decided[0].jump && decided[0].path.is_empty(), "{decided:?}");
	}

	#[test]
	fn the_path_follows_the_roads() {
		let matches =
			match_trace(testmap::ladder(), &[at(40.7504, -111.85), at(40.7508, -111.85)], None);

		assert!(
			matches[1].path.len() >= 2
				&& (matches[1].distance - length(&matches[1].path)).abs() <= 0.5,
			"{matches:?}"
		);
	}

	#[test]
	fn the_detour_limit_disbelieves_a_lap_for_a_few_metres() {
		assert!(detour_limit(6.0) < 100.0);
		assert!(detour_limit(15.0) >= 30.0);
		assert!(detour_limit(150.0) >= 300.0);
	}

	#[test]
	fn one_stray_position_does_not_pull_the_match_off_the_road() {
		let trace = [
			tee_at(-40.0, 0.0),
			tee_at(-20.0, 0.0),
			tee_at(6.0, 20.0),
			tee_at(20.0, 0.0),
			tee_at(40.0, 0.0),
		];
		let matches = match_trace(tee(), &trace, Some(90.0));

		assert_eq!(matches.len(), trace.len());
		assert_eq!(named(&matches[2]), "Main");
	}

	#[test]
	fn turning_off_is_followed() {
		let trace = [
			tee_at(-40.0, 0.0),
			tee_at(-20.0, 0.0),
			tee_at(2.0, 20.0),
			tee_at(0.0, 40.0),
			tee_at(1.0, 60.0),
		];
		let matches = match_trace(tee(), &trace, None);
		let got = &matches[matches.len() - 1].position;

		assert!(got.road.name == "Side" && got.distance <= 5.0, "{got:?}");
	}

	#[test]
	fn positions_on_one_road_are_decided_at_once() {
		let mut m = Matcher::new(tee());
		let first = m.step(tee_at(-80.0, 0.0), 5.0, 0.0);
		let second = m.step(tee_at(-60.0, 0.0), 5.0, 1.0);

		assert!(
			first.len() == 1 && second.len() == 1 && second[0].path.len() >= 2,
			"{first:?} {second:?}"
		);
	}

	#[test]
	fn undecided_positions_are_decided_after_the_lag() {
		let mut m = Matcher::new(testmap::ladder());

		assert!(
			m.step(at(40.7510, -111.84975), 15.0, 0.0).is_empty(),
			"halfway between two streets, want it to wait"
		);
		assert!(m.due(3.0).is_empty());
		assert_eq!(m.due(4.0).len(), 1);
	}

	#[test]
	fn a_report_longer_after_the_last_than_the_lag_is_decided_at_once() {
		let mut m = Matcher::new(testmap::ladder());
		m.step(at(40.7510, -111.84975), 15.0, 0.0);

		assert_eq!(m.step(at(40.7512, -111.84975), 15.0, 5.0).len(), 2);
	}

	#[test]
	fn sitting_still_keeps_the_chain() {
		let mut m = Matcher::new(testmap::ladder());
		m.step(at(40.7505, -111.85), 5.0, 0.0);
		(1..=5).for_each(|i| _ = m.due(10.0 * i as f64));

		let mut decided = m.step(at(40.7507, -111.85), 5.0, 55.0);
		decided.extend(m.flush());

		assert!(decided.len() == 1 && !decided[0].jump, "{decided:?}");
	}

	#[test]
	fn a_decision_that_leads_nowhere_is_put_right() {
		let mut m = Matcher::new(side_by_side());
		m.step(tee_at(0.0, 8.0), 10.0, 0.0);

		let first = m.flush();
		assert!(
			first.len() == 1 && named(&first[0]) == "South",
			"the test needs a wrong decision: {first:?}"
		);

		let mut decided = m.step(tee_at(15.0, 28.0), 5.0, 1.0);
		decided.extend(m.flush());
		assert!(
			decided.len() == 1 && !decided[0].jump && named(&decided[0]) == "North",
			"{decided:?}"
		);
	}

	#[test]
	fn behind_on_a_road_is_how_far_apart_along_it() {
		let h = Holder::new(testmap::ladder());
		let from = spot(&h, at(40.7510, -111.85), Mode::Driving).position;
		let back = spot(&h, at(40.7509, -111.85), Mode::Driving).position;
		let across = spot(&h, at(40.7510, -111.8495), Mode::Driving).position;

		let distance = h.behind(&from, &back).unwrap().expect("the same road");
		assert!((10.0..=12.0).contains(&distance), "{distance:.1} m");
		assert!(h.behind(&from, &across).unwrap().is_none());
	}

	#[test]
	fn the_bearing_follows_the_road() {
		let h = Holder::new(testmap::block(&[]));
		let bearing =
			spot(&h, between(testmap::CORNER_A, testmap::CORNER_B, 0.5), Mode::Driving).bearing;
		let off = short_turn(bearing - testmap::NORTH).abs();

		assert!(off.min(180.0 - off) <= 1.0, "bearing of A to B = {bearing:.1}");
	}

	#[test]
	fn tracking_follows_the_road_driven() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let fixes: Vec<Fix> = (0..20)
			.map(|i| {
				report(
					moved(along_elm(0.1 + 0.04 * i as f64), 0.0, (i % 3 - 1) as f64 * 4.0),
					i as f64,
				)
			})
			.collect();
		let settled = add_all(&mut tracker, &fixes);

		assert!(
			settled.len() == fixes.len() && settled[0].jump,
			"{} settled of {}",
			settled.len(),
			fixes.len()
		);

		for (i, s) in settled.iter().enumerate() {
			assert!(
				named(s) == "Elm Street" && s.at == fixes[i].at && (i == 0 || !s.jump),
				"report {i}: {s:?}"
			);
		}

		let (driven, want) = (
			settled.iter().map(|s| s.distance).sum::<f64>(),
			meters(along_elm(0.1), along_elm(0.86)),
		);
		assert!((driven - want).abs() <= 5.0, "drove {driven:.1} m, want about {want:.1}");
	}

	#[test]
	fn each_report_gets_a_best_guess_straight_away() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let update = tracker.add(&report(moved(along_elm(0.5), 0.0, 6.0), 0.0)).unwrap();
		let now = update.now.clone().unwrap();

		assert!(
			update.placed
				&& now.road.name == "Elm Street"
				&& meters(now.point, along_elm(0.5)) <= 2.0,
			"{update:?}"
		);

		let nowhere = tracker.add(&report(moved(ELM_START, 0.0, -500.0), 1.0)).unwrap();
		assert!(!nowhere.placed, "{nowhere:?}");
	}

	#[test]
	fn a_stray_report_does_not_pull_the_match_off_the_road() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Walking);
		let mut fixes: Vec<Fix> =
			(0..12).map(|i| report(along_elm(0.002 + 0.005 * i as f64), i as f64)).collect();
		let stray = fixes[4].at;
		fixes[4].point = moved(ELM_START, 0.5, 20.0);

		let settled = add_all(&mut tracker, &fixes);
		assert_eq!(settled.len(), fixes.len());

		for (i, s) in settled.iter().enumerate() {
			assert!(
				named(s) == "Elm Street" || s.at == stray,
				"report {i} settled on {:?}",
				named(s)
			);
			assert!(i == 0 || !s.jump, "report {i} broke the chain");
		}
	}

	#[test]
	fn turning_onto_another_road_is_followed() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let elm =
			(0..6).map(|i| report(between(ELM_BEND, ELM_END, 0.9 + 0.02 * i as f64), i as f64));
		let oak = (0..6)
			.map(|i| report(moved(along_oak(0.02 + 0.02 * i as f64), 3.0, 0.0), 6.0 + i as f64));
		let settled = add_all(&mut tracker, &elm.chain(oak).collect::<Vec<_>>());

		assert_eq!(
			(named(&settled[0]), named(&settled[settled.len() - 1])),
			("Elm Street", "Oak Street")
		);
		assert!(settled[1..].iter().all(|s| !s.jump), "the chain broke at the corner");
	}

	#[test]
	fn settling_back_on_a_one_way_street_is_staying_put() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let settled =
			add_all(&mut tracker, &[report(along_elm(0.5), 0.0), report(along_elm(0.49), 1.0)]);

		assert!(
			settled.len() == 2 && !settled[1].jump && settled[1].distance == 0.0,
			"{settled:?}"
		);
		assert!(meters(settled[1].position.point, settled[0].position.point) <= 0.01);
	}

	#[test]
	fn a_long_silence_starts_afresh() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let fixes = [
			report(along_elm(0.2), 0.0),
			report(along_elm(0.21), 1.0),
			report(along_elm(0.6), 180.0),
			report(along_elm(0.61), 181.0),
		];
		let jumps: Vec<bool> = add_all(&mut tracker, &fixes).iter().map(|s| s.jump).collect();

		assert_eq!(jumps, [true, false, true, false]);
	}

	#[test]
	fn a_silence_crossing_a_bridge_carries_on() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let fixes = [
			report(along_elm(0.2), 0.0),
			report(along_elm(0.21), 1.0),
			report(along_elm(0.6), 45.0),
			report(along_elm(0.61), 46.0),
		];
		let settled = add_all(&mut tracker, &fixes);

		assert!(
			settled.len() == 4 && settled[0].jump && !settled[2].jump && settled[2].path.len() >= 2,
			"{settled:?}"
		);
	}

	#[test]
	fn reports_settle_within_the_lag() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let mut waiting = 0;

		for i in 0..30 {
			let update = tracker.add(&report(along_elm(0.1 + 0.01 * i as f64), i as f64)).unwrap();
			waiting += 1 - update.settled.len() as i32;

			assert!(
				waiting as f64 <= SETTLE_LAG,
				"after report {i}, {waiting} reports are waiting"
			);
		}
	}

	#[test]
	fn a_heading_picks_the_road_that_runs_that_way() {
		let fix = Fix {
			speed: Some(5.0),
			heading: Some(84.0),
			..report(moved(ELM_START, 3.0, 8.0), 0.0)
		};
		let east = tracker_on(testmap::elm(), Mode::Walking).add(&fix).unwrap();
		let north = tracker_on(testmap::elm(), Mode::Walking)
			.add(&Fix { heading: Some(0.0), ..fix })
			.unwrap();

		assert!(east.placed && east.now.unwrap().road.name == "Elm Street");
		assert_eq!(north.now.unwrap().road.name, "", "heading north, want the footway");
	}

	#[test]
	fn tracking_needs_a_mode_of_travel() {
		assert!(Tracker::new(testmap::elm(), Mode::Any).is_err());
	}

	#[test]
	fn a_phone_switching_to_walking_is_matched_afresh_on_footpaths() {
		use crate::clean::Activity;
		use crate::network::Class;

		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let driving = Fix { activity: Some(Activity::InVehicle), ..report(along_elm(0.004), 0.0) };
		let parked = tracker.add(&driving).unwrap();
		assert_eq!(parked.now.unwrap().road.name, "Elm Street");

		let walking =
			Fix { activity: Some(Activity::Walking), ..report(moved(ELM_START, 0.5, 4.0), 1.0) };
		let on_foot = tracker.add(&walking).unwrap();
		assert!(
			!on_foot.still && on_foot.now.as_ref().unwrap().road.class == Class::Footway,
			"{on_foot:?}"
		);

		let mut all = on_foot.settled;
		all.extend(tracker.finish().unwrap());
		assert!(
			all.len() == 1 && all[0].jump && all[0].position.road.class == Class::Footway,
			"{all:?}"
		);
	}

	#[test]
	fn the_tracker_hands_back_the_smoothed_estimate() {
		let mut tracker = tracker_on(testmap::elm(), Mode::Driving);
		let got = (0..10)
			.map(|i| tracker.add(&report(along_elm(0.1 + 0.01 * i as f64), i as f64)).unwrap())
			.last()
			.unwrap()
			.smoothed;

		assert!(
			got.at == TRACK_START + 9.0
				&& (got.speed - 8.9).abs() <= 2.0
				&& meters(got.point, along_elm(0.19)) <= 3.0,
			"{got:?}"
		);
	}
}
