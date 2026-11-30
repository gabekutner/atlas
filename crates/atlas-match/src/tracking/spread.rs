use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::io::Result;

use crate::Point;
use crate::geometry::join;
use crate::network::{Candidate, Holder, Mode, Position};
use crate::rules::Leg;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Reached {
	node: u64,
	meters: f64,
}

struct Spread<'a> {
	h: &'a Holder,
	mode: Mode,
	from: &'a Position,
	targets: &'a [Candidate],
	on: HashMap<(u32, usize), Vec<usize>>,
	meters: Vec<f64>,
	against: Vec<bool>,
	direct: Vec<bool>,
	by: Vec<u64>,
	best: HashMap<u64, f64>,
	via: HashMap<u64, u64>,
	queue: BinaryHeap<Reached>,
}

impl Eq for Reached {}

impl Ord for Reached {
	fn cmp(&self, other: &Reached) -> Ordering {
		other.meters.total_cmp(&self.meters)
	}
}

impl PartialOrd for Reached {
	fn partial_cmp(&self, other: &Reached) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl Holder {
	pub(super) fn spread(
		&self,
		from: &Position,
		targets: &[Candidate],
		mode: Mode,
		limit: f64,
	) -> Result<(Vec<f64>, Vec<bool>)> {
		let s = self.spreading(from, targets, mode, limit)?;

		Ok((s.meters, s.against))
	}

	pub(super) fn path(
		&self,
		from: &Position,
		to: &Candidate,
		mode: Mode,
		limit: f64,
	) -> Result<Option<(Vec<Point>, f64)>> {
		let targets = std::slice::from_ref(to);
		let s = self.spreading(from, targets, mode, limit)?;

		if s.meters[0].is_infinite() {
			return Ok(None);
		}

		Ok(Some((s.trace(0)?, s.meters[0])))
	}

	fn spreading<'a>(
		&'a self,
		from: &'a Position,
		targets: &'a [Candidate],
		mode: Mode,
		limit: f64,
	) -> Result<Spread<'a>> {
		let mut s = Spread::new(self, mode, from, targets);
		s.begin()?;

		while let Some(next) = s.queue.pop() {
			if next.meters > limit || s.done(next.meters) {
				break;
			}

			if next.meters > s.best.get(&next.node).copied().unwrap_or(f64::INFINITY) {
				continue;
			}

			s.expand(next)?;
		}

		s.meters
			.iter_mut()
			.filter(|found| **found > limit)
			.for_each(|found| *found = f64::INFINITY);

		Ok(s)
	}

	pub(super) fn line_of(&self, line: &mut Vec<Point>, leg: Leg) -> Result<()> {
		let tile = self.needed(leg.tile)?;
		let shape = self.shape(&tile, leg.segment)?;

		join(line, &leg.line(&shape));

		Ok(())
	}
}

impl<'a> Spread<'a> {
	fn new(h: &'a Holder, mode: Mode, from: &'a Position, targets: &'a [Candidate]) -> Spread<'a> {
		let count = targets.len();
		let mut on: HashMap<(u32, usize), Vec<usize>> = HashMap::new();

		for (i, target) in targets.iter().enumerate() {
			on.entry((target.position.tile, target.position.segment)).or_default().push(i);
		}

		let (meters, against, direct, by) =
			(vec![f64::INFINITY; count], vec![false; count], vec![false; count], vec![0; count]);
		let (best, via, queue) = (HashMap::new(), HashMap::new(), BinaryHeap::new());

		Spread { h, mode, from, targets, on, meters, against, direct, by, best, via, queue }
	}

	fn begin(&mut self) -> Result<()> {
		let from = self.from;
		let stored = self.h.needed(from.tile)?.segment(from.segment);
		let here = Leg { from: from.fraction, ..Leg::on(from.tile, from.segment, false) };

		if self.mode.may(&stored, false) {
			self.offer(here.key(), (1.0 - from.fraction) * stored.meters, None);
		}

		if self.mode.may(&stored, true) {
			self.offer(here.reversed().key(), from.fraction * stored.meters, None);
		}

		for &i in self.on.get(&(from.tile, from.segment)).into_iter().flatten() {
			let ahead = self.targets[i].position.fraction - from.fraction;

			if ahead == 0.0 || self.mode.may(&stored, ahead < 0.0) {
				(self.meters[i], self.against[i], self.direct[i]) =
					(ahead.abs() * stored.meters, ahead < 0.0, true);
			}
		}

		Ok(())
	}

	fn expand(&mut self, at: Reached) -> Result<()> {
		let arrived = Leg::from_key(at.node);
		let by = self.h.needed(arrived.tile)?.segment(arrived.segment);
		let (id, junction) = arrived.end(&by);
		let meeting = self.h.needed(id)?;
		let dead_end = self.h.dead_end(&meeting, junction, arrived, self.mode)?;

		for link in meeting.links(junction) {
			let next = Leg::on(link.tile, link.segment as usize, link.ends);
			let onto = self.h.needed(link.tile)?.segment(next.segment);
			let allowed = self.mode.turn(arrived, &by, next, &onto, dead_end).is_some();

			if allowed
				&& self.mode.may(&onto, link.ends)
				&& !self.mode.banned(&meeting, junction, arrived, next)
			{
				self.leave(at, next, onto.meters);
			}
		}

		Ok(())
	}

	fn leave(&mut self, at: Reached, next: Leg, length: f64) {
		self.offer(next.key(), at.meters + length, Some(at.node));

		for &i in self.on.get(&(next.tile, next.segment)).into_iter().flatten() {
			let fraction = self.targets[i].position.fraction;
			let rest = if next.backward { (1.0 - fraction) * length } else { fraction * length };

			if at.meters + rest < self.meters[i] {
				(self.meters[i], self.against[i], self.direct[i], self.by[i]) =
					(at.meters + rest, next.backward, false, at.node);
			}
		}
	}

	fn offer(&mut self, node: u64, meters: f64, reached_from: Option<u64>) {
		if self.best.get(&node).is_some_and(|old| *old <= meters) {
			return;
		}

		self.best.insert(node, meters);
		self.via.remove(&node);

		if let Some(from) = reached_from {
			self.via.insert(node, from);
		}

		self.queue.push(Reached { node, meters });
	}

	fn done(&self, meters: f64) -> bool {
		self.meters.iter().all(|found| *found <= meters)
	}

	fn trace(&self, i: usize) -> Result<Vec<Point>> {
		let target = &self.targets[i].position;
		let from = if self.against[i] { 1.0 } else { 0.0 };
		let mut last = Leg {
			from,
			to: target.fraction,
			..Leg::on(target.tile, target.segment, self.against[i])
		};
		let mut line = Vec::new();

		if self.direct[i] {
			last.from = self.from.fraction;
			self.h.line_of(&mut line, last)?;

			return Ok(line);
		}

		let mut nodes = vec![self.by[i]];
		while let Some(earlier) = self.via.get(&nodes[nodes.len() - 1]) {
			nodes.push(*earlier);
		}

		for (n, node) in nodes.iter().enumerate().rev() {
			let leg = Leg::from_key(*node);
			let mut leg = Leg::whole(leg.tile, leg.segment, leg.backward);

			if n == nodes.len() - 1 {
				leg.from = self.from.fraction;
			}

			self.h.line_of(&mut line, leg)?;
		}

		self.h.line_of(&mut line, last)?;

		Ok(line)
	}
}

#[cfg(test)]
mod tests {
	use crate::geometry::between;
	use crate::network::{Holder, Mode};
	use crate::testmap::{
		self, ELM_BEND, ELM_END, OAK_END, TEST_FOOTWAY_CENTIMETERS, TEST_STREET_CENTIMETERS,
	};
	use crate::tracking::tests::spot;

	#[test]
	fn spread_measures_along_the_roads_and_obeys_one_ways() {
		let h = Holder::new(testmap::elm());
		let (street, oak) =
			(TEST_STREET_CENTIMETERS as f64 / 100.0, TEST_FOOTWAY_CENTIMETERS as f64 / 100.0);
		let early = spot(&h, between(testmap::ELM_START, ELM_BEND, 0.5), Mode::Driving);
		let late = spot(&h, between(ELM_BEND, ELM_END, 0.5), Mode::Driving);
		let up = spot(&h, between(ELM_END, OAK_END, 0.5), Mode::Driving);

		let (ahead, against) =
			h.spread(&early.position, &[late.clone(), up.clone()], Mode::Driving, 5000.0).unwrap();
		assert!((ahead[0] - street / 2.0).abs() <= 0.5 && !against[0], "{ahead:?} {against:?}");
		assert!(
			(ahead[1] - (street * 0.75 + oak / 2.0)).abs() <= 0.5 && !against[1],
			"{ahead:?} {against:?}"
		);

		let (back, _) =
			h.spread(&late.position, std::slice::from_ref(&early), Mode::Driving, 5000.0).unwrap();
		assert!(back[0].is_infinite(), "back up a one-way street: {back:?}");

		let (on_foot, against) =
			h.spread(&late.position, std::slice::from_ref(&early), Mode::Walking, 5000.0).unwrap();
		assert!((on_foot[0] - street / 2.0).abs() <= 0.5 && against[0], "{on_foot:?} {against:?}");

		let (short, _) = h.spread(&early.position, &[up], Mode::Driving, 500.0).unwrap();
		assert!(short[0].is_infinite(), "with a 500 m limit: {short:?}");
	}

	#[test]
	fn the_path_honours_banned_turns() {
		let h = Holder::new(testmap::block(&[testmap::Ban { from: 2, via: 3, to: 0 }]));
		let (from, to) = (
			spot(&h, testmap::near_d(), Mode::Driving),
			spot(&h, testmap::near_a(), Mode::Driving),
		);

		let (_, distance) =
			h.path(&from.position, &to, Mode::Driving, 1000.0).unwrap().expect("a way round");
		assert!((distance - 262.0).abs() <= 2.0, "path {distance:.1} m, want the 262 m way round");

		let (within, _) = h.spread(&from.position, &[to], Mode::Driving, 200.0).unwrap();
		assert!(
			within[0].is_infinite(),
			"within 200 m: {within:?}, want no way with the short one banned"
		);
	}

	#[test]
	fn only_banned_turns_are_banned() {
		let h = Holder::new(testmap::block(&[testmap::Ban { from: 2, via: 3, to: 0 }]));
		let stored = h.needed(spot(&h, testmap::near_d(), Mode::Driving).position.tile).unwrap();
		let id = stored.id;

		assert!(stored.banned(3, (id, 2), (id, 3)));

		for [via, from, to] in [[3, 3, 2], [2, 2, 1], [3, 2, 2], [0, 2, 3]] {
			assert!(!stored.banned(via, (id, from), (id, to)), "turn {via} {from} {to} is banned");
		}
	}
}
