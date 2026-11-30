use std::collections::BTreeMap;
use std::path::Path;

use osmpbf::{PrimitiveBlock, Way};

use crate::cells::network::{self, Junction, Network};
use crate::read::controls::{self, Control};
use crate::read::points::{Point, PointTable, length};
use crate::read::restrictions::Restrictions;
use crate::read::rules::{self, CAR, Road};
use crate::read::{Pass, Tags, scan};
use crate::roads::bins::{Bins, Cell};
use crate::roads::islands::{Islands, Sizes};
use crate::roads::tile::{self, AT_END, Address, Segment};
use crate::roads::turns::{Meetings, Side};
use crate::roads::{headings, road_of};
use crate::shared::grid::Grid;
use crate::shared::spool::{Spool, Spooled};
use crate::{Result, SORT_LIMIT};

pub struct Cut {
	pub count: u64,
	pub segments: Spooled,
	pub links: Spooled,
	pub bins: Spooled,
	pub meetings: Meetings,
	pub islands: Sizes,
	pub network: Network,
}

struct Cutter<'a> {
	grid: Grid,
	bins: Bins,
	table: PointTable,
	restrictions: &'a Restrictions,
	islands: Islands,
	network: Network,
	out: Output,
	scratch: Scratch,
}

struct Output {
	segments: Spool,
	links: Spool,
	bins: Spool,
	next: BTreeMap<u32, u32>,
	meetings: Meetings,
	count: u64,
}

#[derive(Default)]
struct Scratch {
	points: Vec<Point>,
	ids: Vec<i64>,
	controls: Vec<Control>,
	touched: Vec<Cell>,
	record: Vec<u8>,
}

#[derive(Clone, Copy)]
struct Span {
	start: usize,
	end: usize,
	centimeters: u32,
	headings: [u8; 2],
}

pub fn run(
	extract: &str,
	work: &Path,
	grid: Grid,
	restrictions: &Restrictions,
	per_tile: &BTreeMap<u32, u32>,
) -> Result<Cut> {
	let bins = Bins::new(grid).ok_or("tile size does not divide into bins evenly")?;
	let (table, islands) = (PointTable::open(&work.join("points"))?, Islands::new(per_tile));
	let (network, out) = (Network::new(per_tile), Output::create(work)?);
	let scratch = Scratch::default();
	let mut cutter = Cutter { grid, bins, table, restrictions, islands, network, out, scratch };
	scan(extract, &mut cutter)?;

	let Output { segments, links, bins, meetings, count, .. } = cutter.out;
	let (segments, links, bins) = (segments.finish()?, links.finish()?, bins.finish()?);

	let (islands, network) = (cutter.islands.finish(), cutter.network);

	Ok(Cut { count, segments, links, bins, meetings, islands, network })
}

impl Output {
	fn create(work: &Path) -> Result<Output> {
		let segments = Spool::create(work, "segments", SORT_LIMIT)?;
		let links = Spool::create(work, "links", SORT_LIMIT)?;
		let bins = Spool::create(work, "bins", SORT_LIMIT)?;
		let (next, meetings) = (BTreeMap::new(), Meetings::default());

		Ok(Output { segments, links, bins, next, meetings, count: 0 })
	}
}

impl Pass for Cutter<'_> {
	fn block(&mut self, block: &PrimitiveBlock) -> Result<()> {
		for group in block.groups() {
			for way in group.ways() {
				self.way(&way)?;
			}
		}

		Ok(())
	}
}

impl Cutter<'_> {
	fn way(&mut self, way: &Way) -> Result<()> {
		if way.refs().len() < 2 {
			return Ok(());
		}

		let Some(road) = road_of(way) else {
			return Ok(());
		};

		self.scratch.points.clear();
		self.scratch.ids.clear();

		for id in way.refs() {
			if let Some(point) = self.table.find(id as u64) {
				self.scratch.points.push(point);
				self.scratch.ids.push(id);
			}
		}

		let name = rules::label(&Tags::new(way.tags().collect()));
		let points = &self.scratch.points;
		let junctions: Vec<usize> =
			(0..points.len()).filter(|&i| points[i].is_junction()).collect();

		for pair in junctions.windows(2) {
			let points = &self.scratch.points[pair[0]..=pair[1]];
			let (centimeters, ends) =
				((length(points) * 100.0).round() as u32, headings::at_ends(points));
			let span = Span { start: pair[0], end: pair[1], centimeters, headings: ends };

			self.scratch.controls.clear();
			controls::along(points, &mut self.scratch.controls);

			let stored = self.segment(span, road, &name)?;
			self.meet(span.start, way.id(), stored);
			self.meet(span.end, way.id(), stored);
		}

		Ok(())
	}

	fn segment(&mut self, span: Span, road: Road, name: &str) -> Result<Address> {
		let Span { start, end, centimeters, headings } = span;
		let (from, to) = (self.scratch.points[start], self.address(self.scratch.points[end]));
		let segment = Segment { from: from.index, to, road: road.bytes(), centimeters, headings };
		let tile = self.grid.tile(from.latitude, from.longitude);

		let Scratch { points, controls, record, .. } = &mut self.scratch;
		record.clear();
		segment.encode(record, &points[start + 1..end], controls, name);
		self.out.segments.add(tile, record)?;
		self.out.count += 1;

		let next = self.out.next.entry(tile).or_insert(0);
		let stored = Address { tile, index: *next };
		let stored_end = Address { tile, index: *next | AT_END };
		*next += 1;

		self.out.links.add(tile, &tile::encode_entry(segment.from, stored))?;
		self.out.links.add(to.tile, &tile::encode_entry(to.index, stored_end))?;

		if road.flags & CAR != 0 {
			self.connect(span, road, stored);
		}

		self.bin(start, end, stored)?;

		Ok(stored)
	}

	fn bin(&mut self, start: usize, end: usize, stored: Address) -> Result<()> {
		let Scratch { points, touched, .. } = &mut self.scratch;
		touched.clear();

		for pair in points[start..=end].windows(2) {
			self.bins.touched(pair[0], pair[1], touched);
		}

		touched.sort_unstable();
		touched.dedup();

		for cell in touched.iter() {
			self.out.bins.add(cell.tile, &tile::encode_entry(cell.bin, stored))?;
		}

		Ok(())
	}

	fn meet(&mut self, end: usize, way: i64, segment: Address) {
		let id = self.scratch.ids[end];
		if !self.restrictions.is_via(id) {
			return;
		}

		let junction = self.address(self.scratch.points[end]);
		self.out.meetings.add(id, junction, Side { way, segment });
	}

	fn connect(&mut self, span: Span, road: Road, stored: Address) {
		let points = &self.scratch.points;
		let (from, to) = (self.junction(points[span.start]), self.junction(points[span.end]));
		self.islands.join((from.tile, from.index), (to.tile, to.index));

		let (centimeters, headings, along) =
			(span.centimeters, span.headings, &self.scratch.controls);
		let kept = network::Road::new(stored, road.bytes(), centimeters, headings, along);
		self.network.add(from, to, kept);
	}

	fn junction(&self, point: Point) -> Junction {
		let Address { tile, index } = self.address(point);

		Junction { tile, index, latitude: point.latitude, longitude: point.longitude }
	}

	fn address(&self, point: Point) -> Address {
		Address { tile: self.grid.tile(point.latitude, point.longitude), index: point.index }
	}
}
