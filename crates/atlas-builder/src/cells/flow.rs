use std::collections::VecDeque;

const ENDS: f64 = 0.25;
const SOURCE: u8 = 1;
const SINK: u8 = 2;
const SQUEEZED_SOURCE: u32 = 0;
const SQUEEZED_SINK: u32 = 1;
const FIRST_MIDDLE: u32 = 2;

pub struct Local {
	pub nodes: Vec<u32>,
	pub starts: Vec<u32>,
	pub targets: Vec<u32>,
	pub reverse: Vec<u32>,
}

impl Local {
	fn arcs(&self, node: u32) -> std::ops::Range<usize> {
		self.starts[node as usize] as usize..self.starts[node as usize + 1] as usize
	}

	pub fn cut(&self, order: &[u32]) -> (u32, Vec<bool>) {
		let size = self.nodes.len();
		let ends = ((size as f64 * ENDS) as usize).max(1);
		let mut role = vec![0u8; size];

		for &n in &order[..ends] {
			role[n as usize] = SOURCE;
		}

		for &n in &order[size - ends..] {
			role[n as usize] = SINK;
		}

		let (squeezed, number) = self.squeezed(&role);
		let mut flow = Flow::new(&squeezed);
		let mut total = 0;

		while flow.layer() {
			total += flow.push_all();
		}

		let (near, far) = (flow.reachable(), flow.reaching());
		let near: Vec<bool> = number.iter().map(|&n| near[n as usize]).collect();
		let far: Vec<bool> = number.iter().map(|&n| far[n as usize]).collect();

		(total, if imbalance(&near) <= imbalance(&far) { near } else { far })
	}

	fn squeezed(&self, role: &[u8]) -> (Local, Vec<u32>) {
		let mut next = FIRST_MIDDLE;
		let mut number = vec![0u32; role.len()];

		for (i, &kind) in role.iter().enumerate() {
			number[i] = match kind {
				SOURCE => SQUEEZED_SOURCE,
				SINK => SQUEEZED_SINK,
				_ => {
					next += 1;
					next - 1
				}
			};
		}

		let count = next as usize;
		let mut starts = vec![0u32; count + 1];
		for u in 0..role.len() {
			for arc in self.arcs(u as u32) {
				let v = self.targets[arc] as usize;
				let (a, b) = (number[u], number[v]);
				if v > u && a != b {
					starts[a as usize + 1] += 1;
					starts[b as usize + 1] += 1;
				}
			}
		}

		for i in 0..count {
			starts[i + 1] += starts[i];
		}

		let arcs = starts[count] as usize;
		let (mut at, mut targets, mut reverse) =
			(starts.clone(), vec![0u32; arcs], vec![0u32; arcs]);
		for u in 0..role.len() {
			for arc in self.arcs(u as u32) {
				let v = self.targets[arc] as usize;
				let (a, b) = (number[u], number[v]);
				if v <= u || a == b {
					continue;
				}

				let (one, other) = (at[a as usize], at[b as usize]);
				(targets[one as usize], targets[other as usize]) = (b, a);
				(reverse[one as usize], reverse[other as usize]) = (other, one);
				at[a as usize] += 1;
				at[b as usize] += 1;
			}
		}

		(Local { nodes: (0..count as u32).collect(), starts, targets, reverse }, number)
	}
}

struct Flow<'a> {
	local: &'a Local,
	flow: Vec<i8>,
	depth: Vec<i32>,
	next: Vec<u32>,
}

impl Flow<'_> {
	fn new(local: &Local) -> Flow<'_> {
		let size = local.nodes.len();
		let (flow, depth, next) = (vec![0i8; local.targets.len()], vec![0; size], vec![0; size]);

		Flow { local, flow, depth, next }
	}

	fn open(&self, arc: usize) -> bool {
		self.flow[arc] < 1
	}

	fn layer(&mut self) -> bool {
		self.depth.fill(-1);
		self.depth[SQUEEZED_SOURCE as usize] = 0;
		let mut queue = VecDeque::from([SQUEEZED_SOURCE]);
		let mut sink = i32::MAX;

		while let Some(u) = queue.pop_front() {
			if self.depth[u as usize] >= sink {
				break;
			}

			for arc in self.local.arcs(u) {
				let v = self.local.targets[arc];
				if !self.open(arc) || self.depth[v as usize] >= 0 {
					continue;
				}

				self.depth[v as usize] = self.depth[u as usize] + 1;
				if v == SQUEEZED_SINK {
					sink = self.depth[v as usize];
				} else {
					queue.push_back(v);
				}
			}
		}

		for (i, next) in self.next.iter_mut().enumerate() {
			*next = self.local.starts[i];
		}

		sink != i32::MAX
	}

	fn push_all(&mut self) -> u32 {
		let mut pushed = 0;
		let mut path: Vec<usize> = Vec::new();
		let mut at = SQUEEZED_SOURCE;

		loop {
			if at == SQUEEZED_SINK {
				for &arc in &path {
					self.flow[arc] += 1;
					self.flow[self.local.reverse[arc] as usize] -= 1;
				}

				pushed += 1;
				path.clear();
				at = SQUEEZED_SOURCE;
				continue;
			}

			let end = self.local.starts[at as usize + 1];
			let mut advanced = false;

			while self.next[at as usize] < end {
				let arc = self.next[at as usize] as usize;
				let v = self.local.targets[arc];

				if self.open(arc) && self.depth[v as usize] == self.depth[at as usize] + 1 {
					path.push(arc);
					at = v;
					advanced = true;
					break;
				}

				self.next[at as usize] += 1;
			}

			if advanced {
				continue;
			}

			if at == SQUEEZED_SOURCE {
				return pushed;
			}

			self.depth[at as usize] = -1;
			let arc = path.pop().unwrap();
			at = self.local.targets[self.local.reverse[arc] as usize];
			self.next[at as usize] += 1;
		}
	}

	fn reachable(&self) -> Vec<bool> {
		let mut seen = vec![false; self.local.nodes.len()];
		let mut stack = vec![SQUEEZED_SOURCE];
		seen[SQUEEZED_SOURCE as usize] = true;

		while let Some(u) = stack.pop() {
			for arc in self.local.arcs(u) {
				let v = self.local.targets[arc];
				if self.open(arc) && !seen[v as usize] {
					seen[v as usize] = true;
					stack.push(v);
				}
			}
		}

		seen
	}

	fn reaching(&self) -> Vec<bool> {
		let mut reaches = vec![false; self.local.nodes.len()];
		let mut stack = vec![SQUEEZED_SINK];
		reaches[SQUEEZED_SINK as usize] = true;

		while let Some(v) = stack.pop() {
			for arc in self.local.arcs(v) {
				let u = self.local.targets[arc];
				if self.open(self.local.reverse[arc] as usize) && !reaches[u as usize] {
					reaches[u as usize] = true;
					stack.push(u);
				}
			}
		}

		reaches.iter().map(|&r| !r).collect()
	}
}

pub fn imbalance(side: &[bool]) -> usize {
	side.iter().filter(|&&s| s).count().abs_diff(side.len() / 2)
}
