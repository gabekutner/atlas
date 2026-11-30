use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

use crate::cells::costs::{self, ABOUT_TURN_DELAY, Choice, Cost, Ratios};
use crate::cells::network::{Adjacent, Network};
use crate::cells::split::Cells;
use crate::read::rules::{CAR_BACKWARD, CAR_FORWARD};

const NO_CHILD: u32 = u32::MAX;

pub type Leg = u32;

pub struct Graph<'a> {
	pub network: &'a Network,
	pub cells: &'a Cells,
	pub roads: Adjacent,
	pub bans: &'a HashSet<(u32, u32)>,
}

pub struct Clique {
	pub entries: Vec<u32>,
	pub exits: Vec<u32>,
	pub costs: Vec<Vec<Choice>>,
}

pub fn road_of(leg: Leg) -> usize {
	(leg >> 1) as usize
}

pub fn is_backward(leg: Leg) -> bool {
	leg & 1 == 1
}

impl Graph<'_> {
	pub fn leaves(&self, leg: Leg) -> u32 {
		let (a, b) = self.network.edges[road_of(leg)];
		if is_backward(leg) { b } else { a }
	}

	pub fn arrives(&self, leg: Leg) -> u32 {
		let (a, b) = self.network.edges[road_of(leg)];
		if is_backward(leg) { a } else { b }
	}

	fn allowed(&self, leg: Leg) -> bool {
		let flag = if is_backward(leg) { CAR_BACKWARD } else { CAR_FORWARD };

		self.network.roads[road_of(leg)].flags & flag != 0
	}

	fn away(&self, node: u32) -> impl Iterator<Item = Leg> + '_ {
		let roads = self.roads.of(node).iter();
		let legs =
			roads.map(move |&road| road * 2 + (self.network.edges[road as usize].0 != node) as u32);

		legs.filter(|&leg| self.allowed(leg))
	}

	fn drive(&self, leg: Leg) -> Cost {
		Cost::driving(&self.network.roads[road_of(leg)], is_backward(leg))
	}

	fn turn(&self, arrived: Leg, next: Leg) -> Option<f64> {
		let (by, onto) = (road_of(arrived), road_of(next));
		if self.bans.contains(&(by as u32, onto as u32)) {
			return None;
		}

		if by == onto {
			return self.dead_end(arrived).then_some(ABOUT_TURN_DELAY);
		}

		Some(costs::turn(self.heading(next, false) - self.heading(arrived, true)))
	}

	fn dead_end(&self, arrived: Leg) -> bool {
		let by = road_of(arrived) as u32;
		let mut others = self.away(self.arrives(arrived)).filter(|&leg| road_of(leg) as u32 != by);

		others.all(|leg| self.bans.contains(&(by, road_of(leg) as u32)))
	}

	fn heading(&self, leg: Leg, arriving: bool) -> f64 {
		let road = &self.network.roads[road_of(leg)];
		let stored = if is_backward(leg) == arriving { road.headings[0] } else { road.headings[1] };
		let around = if is_backward(leg) { 180.0 } else { 0.0 };

		stored as f64 * 360.0 / 256.0 + around
	}

	fn inside(&self, node: u32, level: usize, cell: u32) -> bool {
		self.cells.at(node, level) == cell
	}

	fn edges_of(&self, nodes: &[u32], level: usize, cell: u32) -> (Vec<Leg>, Vec<Leg>) {
		let (mut entries, mut exits) = (Vec::new(), Vec::new());

		for &node in nodes {
			for leg in self.away(node) {
				if !self.inside(self.arrives(leg), level, cell) {
					exits.push(leg);
				}
			}

			for &road in self.roads.of(node) {
				let leg = road * 2 + (self.network.edges[road as usize].1 != node) as u32;
				if self.allowed(leg) && !self.inside(self.leaves(leg), level, cell) {
					entries.push(leg);
				}
			}
		}

		(entries, exits)
	}

	pub fn clique(&self, nodes: &[u32], level: usize, cell: u32, through: &Through) -> Clique {
		let (entries, exits) = self.edges_of(nodes, level, cell);
		let mut choices: Vec<Vec<Choice>> = vec![Vec::new(); entries.len() * exits.len()];
		let cases = costs::cases();

		for (case, ratios) in cases.iter().enumerate() {
			let search = match through {
				Through::Roads => self.roads_inside(nodes, level, cell, &entries, ratios),
				Through::Cells(below) => self.cells_inside(nodes, level, &entries, below, ratios),
			};

			let mut labels = Labels::new(search.legs.len());
			for (row, &entry) in entries.iter().enumerate() {
				search.run(search.number[&entry], &mut labels);
				for (column, &exit) in exits.iter().enumerate() {
					let (from, to) = (search.number[&entry], search.number[&exit]);
					if let Some(cost) = search.cost(self, through, &labels, from, to) {
						let found = Choice { case: case as u8, cost };
						costs::keep(&mut choices[row * exits.len() + column], found, &cases);
					}
				}
			}
		}

		Clique { entries, exits, costs: choices }
	}

	fn roads_inside(
		&self,
		nodes: &[u32],
		level: usize,
		cell: u32,
		entries: &[Leg],
		ratios: &Ratios,
	) -> Search {
		let mut search = Search::default();
		for &leg in entries {
			search.add(leg);
		}

		for &node in nodes {
			for leg in self.away(node) {
				search.add(leg);
			}
		}

		search.starts.push(0);
		for i in 0..search.legs.len() {
			let leg = search.legs[i];
			let ends_inside = self.inside(self.arrives(leg), level, cell);

			for next in self.away(self.arrives(leg)).filter(|_| ends_inside) {
				if let Some(step) = self.step(leg, next) {
					let (to, seconds) = (search.number[&next], step.under(ratios));
					let arc = Arc { to, seconds, from: leg, child: NO_CHILD, pair: 0, choice: 0 };
					search.arcs.push(arc);
				}
			}

			search.starts.push(search.arcs.len() as u32);
		}

		search
	}

	fn cells_inside(
		&self,
		nodes: &[u32],
		level: usize,
		entries: &[Leg],
		below: &HashMap<u32, Clique>,
		ratios: &Ratios,
	) -> Search {
		let mut search = Search::default();
		let mut children: Vec<u32> =
			nodes.iter().map(|&node| self.cells.at(node, level - 1)).collect();
		children.sort_unstable();
		children.dedup();

		for &leg in entries {
			search.add(leg);
		}

		for clique in children.iter().filter_map(|child| below.get(child)) {
			for &leg in clique.entries.iter().chain(&clique.exits) {
				search.add(leg);
			}
		}

		let mut steps: Vec<Vec<Arc>> = vec![Vec::new(); search.legs.len()];
		for &child in &children {
			let Some(clique) = below.get(&child) else {
				continue;
			};

			for (row, &entry) in clique.entries.iter().enumerate() {
				for (column, &exit) in clique.exits.iter().enumerate() {
					let pair = row * clique.exits.len() + column;
					if let Some((choice, seconds)) = costs::quickest(&clique.costs[pair], ratios) {
						let (to, pair) = (search.number[&exit], pair as u32);
						let arc = Arc { to, seconds, from: entry, child, pair, choice };
						steps[search.number[&entry] as usize].push(arc);
					}
				}
			}
		}

		search.starts.push(0);
		for from in steps {
			search.arcs.extend(from);
			search.starts.push(search.arcs.len() as u32);
		}

		search
	}

	fn step(&self, leg: Leg, next: Leg) -> Option<Cost> {
		Some(Cost::waiting(self.turn(leg, next)?).plus(&self.drive(next)))
	}
}

pub enum Through<'a> {
	Roads,
	Cells(&'a HashMap<u32, Clique>),
}

#[derive(Clone, Copy)]
struct Arc {
	to: u32,
	seconds: f64,
	from: Leg,
	child: u32,
	pair: u32,
	choice: u32,
}

#[derive(Default)]
struct Search {
	legs: Vec<Leg>,
	number: HashMap<Leg, u32>,
	starts: Vec<u32>,
	arcs: Vec<Arc>,
}

struct Labels {
	seconds: Vec<f64>,
	came: Vec<u32>,
	touched: Vec<u32>,
}

impl Labels {
	fn new(size: usize) -> Labels {
		let (seconds, came) = (vec![f64::INFINITY; size], vec![u32::MAX; size]);

		Labels { seconds, came, touched: Vec::new() }
	}

	fn clear(&mut self) {
		for &at in &self.touched {
			(self.seconds[at as usize], self.came[at as usize]) = (f64::INFINITY, u32::MAX);
		}

		self.touched.clear();
	}
}

impl Search {
	fn add(&mut self, leg: Leg) {
		if !self.number.contains_key(&leg) {
			self.number.insert(leg, self.legs.len() as u32);
			self.legs.push(leg);
		}
	}

	fn run(&self, from: u32, labels: &mut Labels) {
		labels.clear();
		(labels.seconds[from as usize], labels.came[from as usize]) = (0.0, u32::MAX);
		labels.touched.push(from);
		let mut queue = BinaryHeap::from([Queued(0.0, from)]);

		while let Some(Queued(seconds, at)) = queue.pop() {
			if seconds > labels.seconds[at as usize] {
				continue;
			}

			for arc in self.starts[at as usize]..self.starts[at as usize + 1] {
				let (to, total) =
					(self.arcs[arc as usize].to, seconds + self.arcs[arc as usize].seconds);
				if total < labels.seconds[to as usize] {
					(labels.seconds[to as usize], labels.came[to as usize]) = (total, arc);
					labels.touched.push(to);
					queue.push(Queued(total, to));
				}
			}
		}
	}

	fn cost(
		&self,
		graph: &Graph,
		through: &Through,
		labels: &Labels,
		entry: u32,
		exit: u32,
	) -> Option<Cost> {
		if labels.seconds[exit as usize].is_infinite() {
			return None;
		}

		let (mut total, mut at) = (Cost::NOTHING, exit);
		while at != entry {
			let arc = self.arcs[labels.came[at as usize] as usize];
			let step = match through {
				Through::Cells(below) => {
					below[&arc.child].costs[arc.pair as usize][arc.choice as usize].cost
				}
				Through::Roads => graph.step(arc.from, self.legs[at as usize])?,
			};

			total = total.plus(&step);
			at = self.number[&arc.from];
		}

		Some(total)
	}
}

#[derive(PartialEq)]
struct Queued(f64, Leg);

impl Eq for Queued {}

impl Ord for Queued {
	fn cmp(&self, other: &Queued) -> Ordering {
		other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
	}
}

impl PartialOrd for Queued {
	fn partial_cmp(&self, other: &Queued) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::cells::costs::TURN_DELAY;
	use crate::cells::network::tests::grid;
	use crate::cells::split::partition;

	fn graph<'a>(
		network: &'a Network,
		cells: &'a Cells,
		bans: &'a HashSet<(u32, u32)>,
	) -> Graph<'a> {
		let roads = Adjacent::roads(network.junctions.len(), &network.edges);

		Graph { network, cells, roads, bans }
	}

	#[test]
	fn turns_cost_what_the_engine_charges() {
		let (network, bans) = (grid(2, 2), HashSet::new());
		let cells = partition(&network, &[4]);
		let g = graph(&network, &cells, &bans);
		let (east, north) = (0, 2);

		assert_eq!(g.turn(east, north * 2), Some(TURN_DELAY));
		assert_eq!(g.turn(east * 2, east * 2 + 1), None);
		assert_eq!(g.turn(north * 2 + 1, north * 2), None);
	}

	#[test]
	fn a_banned_turn_is_never_taken() {
		let network = grid(2, 2);
		let bans = HashSet::from([(0, 2)]);
		let cells = partition(&network, &[4]);
		let g = graph(&network, &cells, &bans);

		assert_eq!(g.turn(0, 2 * 2), None);
	}

	#[test]
	fn a_dead_end_lets_a_car_turn_around() {
		let network = grid(1, 3);
		let (bans, cells) = (HashSet::new(), partition(&network, &[3]));
		let g = graph(&network, &cells, &bans);

		assert_eq!(g.turn(2, 3), Some(ABOUT_TURN_DELAY));
	}

	#[test]
	fn every_road_into_a_cell_can_reach_every_road_out() {
		let (network, bans) = (grid(6, 6), HashSet::new());
		let cells = partition(&network, &[18]);
		let g = graph(&network, &cells, &bans);
		let nodes: Vec<u32> = (0..36).filter(|&node| cells.at(node, 1) == 0).collect();
		let clique = g.clique(&nodes, 1, 0, &Through::Roads);

		assert!(!clique.entries.is_empty() && !clique.exits.is_empty());
		assert!(clique.costs.iter().all(|choices| !choices.is_empty()));
	}
}
