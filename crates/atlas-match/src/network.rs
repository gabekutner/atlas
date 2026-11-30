use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::{Error, ErrorKind, Result};
use std::sync::Arc;

use atlas_reader::Tiles;
use atlas_reader::grid::Grid;
use atlas_reader::tile::{CAR_BACKWARD, CAR_FORWARD, FOOT, ISLAND, Segment, Tile};
use serde::{Deserialize, Serialize};

use crate::Point;
use crate::geometry::{METERS_PER_DEGREE, Plane, bearing_at, closest_to_origin};

pub const SEARCH_LIMIT: f64 = 2000.0;

const MAX_RINGS: i64 = 64;
const MAX_CANDIDATES: usize = 20;
const UNITS_PER_DEGREE: f64 = 1e7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Mode {
	Any,
	Driving,
	Walking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Class {
	Motorway,
	Trunk,
	Primary,
	Secondary,
	Tertiary,
	Unclassified,
	Residential,
	LivingStreet,
	Service,
	Pedestrian,
	Footway,
	Path,
	Steps,
	Unknown,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Road {
	pub name: String,
	pub class: Class,
	pub speed_limit: u8,
	pub one_way: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Position {
	pub road: Road,
	pub point: Point,
	pub distance: f64,
	pub tile: u32,
	pub segment: usize,
	pub fraction: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Candidate {
	pub position: Position,
	pub bearing: f64,
}

pub struct Holder {
	tiles: Arc<Tiles>,
	held: RefCell<HashMap<u32, Arc<Tile>>>,
}

struct Search<'a> {
	h: &'a Holder,
	flat: Plane,
	mode: Mode,
	distance: f64,
	east: f64,
	north: f64,
	found: Option<(Arc<Tile>, usize)>,
	fraction: f64,
	shape: Vec<Point>,
}

impl Mode {
	pub fn allows(self, s: &Segment) -> bool {
		match self {
			Mode::Driving => s.flags & (CAR_FORWARD | CAR_BACKWARD) != 0 && s.flags & ISLAND == 0,
			Mode::Walking => s.flags & FOOT != 0,
			Mode::Any => true,
		}
	}
}

impl Class {
	pub fn stored(class: u8) -> Class {
		use Class::*;
		let all = [
			Motorway,
			Trunk,
			Primary,
			Secondary,
			Tertiary,
			Unclassified,
			Residential,
			LivingStreet,
		];
		let rest = [Service, Pedestrian, Footway, Path, Steps];

		all.into_iter().chain(rest).nth(class as usize).unwrap_or(Unknown)
	}

	pub fn name(self) -> &'static str {
		match self {
			Class::Motorway => "motorway",
			Class::Trunk => "trunk",
			Class::Primary => "primary",
			Class::Secondary => "secondary",
			Class::Tertiary => "tertiary",
			Class::Unclassified => "unclassified",
			Class::Residential => "residential",
			Class::LivingStreet => "living street",
			Class::Service => "service",
			Class::Pedestrian => "pedestrian",
			Class::Footway => "footway",
			Class::Path => "path",
			Class::Steps => "steps",
			Class::Unknown => "unknown",
		}
	}
}

impl Holder {
	pub fn new(tiles: Arc<Tiles>) -> Holder {
		Holder { tiles, held: RefCell::default() }
	}

	pub fn tile(&self, id: u32) -> Result<Option<Arc<Tile>>> {
		if let Some(tile) = self.held.borrow().get(&id) {
			return Ok(Some(Arc::clone(tile)));
		}

		let found = self.tiles.tile(id)?;
		if let Some(tile) = &found {
			self.held.borrow_mut().insert(id, Arc::clone(tile));
		}

		Ok(found)
	}

	pub fn needed(&self, id: u32) -> Result<Arc<Tile>> {
		let missing = || {
			Error::new(
				ErrorKind::InvalidData,
				format!("tile {id} is missing but a road leads into it"),
			)
		};

		self.tile(id)?.ok_or_else(missing)
	}

	pub fn shape(&self, tile: &Tile, i: usize) -> Result<Vec<Point>> {
		let segment = tile.segment(i);
		let end = self.needed(segment.to_tile)?;
		let mut points = vec![tile.junction(segment.from as usize)];

		points.extend(tile.bends(i));
		points.push(end.junction(segment.to as usize));

		Ok(points)
	}

	pub fn nearest(&self, p: Point, mode: Mode) -> Result<Option<Position>> {
		let grid = self.tiles.grid();
		let (row, column) = grid.bin(p);
		let mut s = Search::new(self, p, mode);

		for ring in 0..=MAX_RINGS {
			s.ring(row, column, ring)?;

			let reach = reach(grid, p, row, column, ring);
			if s.distance <= reach || reach >= SEARCH_LIMIT {
				break;
			}
		}

		if s.found.is_none() || s.distance > SEARCH_LIMIT {
			return Ok(None);
		}

		Ok(Some(s.position()))
	}

	pub fn candidates(&self, p: Point, mode: Mode, radius: f64) -> Result<Vec<Candidate>> {
		let grid = self.tiles.grid();
		let (row, column) = grid.bin(p);
		let mut s = Search::new(self, p, mode);

		let bin_meters = grid.bin_size() as f64 / UNITS_PER_DEGREE * METERS_PER_DEGREE;
		let rows = (radius / bin_meters).ceil() as i64;
		let columns =
			((radius / (bin_meters * s.flat.shrink.max(1e-6))).ceil() as i64).min(MAX_RINGS);
		let (mut seen, mut found) = (HashSet::new(), Vec::new());

		for r in row - rows..=row + rows {
			for c in column - columns..=column + columns {
				s.gather(r, c, radius, &mut seen, &mut found)?;
			}
		}

		found.sort_by(|a: &Candidate, b| a.position.distance.total_cmp(&b.position.distance));
		found.truncate(MAX_CANDIDATES);

		Ok(found)
	}
}

impl<'a> Search<'a> {
	fn new(h: &'a Holder, p: Point, mode: Mode) -> Search<'a> {
		let (distance, east, north, fraction) = (f64::INFINITY, 0.0, 0.0, 0.0);

		Search {
			h,
			flat: Plane::new(p),
			mode,
			distance,
			east,
			north,
			found: None,
			fraction,
			shape: Vec::new(),
		}
	}

	fn ring(&mut self, row: i64, column: i64, ring: i64) -> Result<()> {
		for r in row - ring..=row + ring {
			let edge = ring == 0 || r == row - ring || r == row + ring;
			let step = if edge { 1 } else { 2 * ring as usize };

			for c in (column - ring..=column + ring).step_by(step) {
				self.bin(r, c)?;
			}
		}

		Ok(())
	}

	fn bin(&mut self, row: i64, column: i64) -> Result<()> {
		let Some(tile) = self.listed(row, column)? else {
			return Ok(());
		};

		for (owner, index) in tile.0.binned(tile.1) {
			self.consider(owner, index as usize)?;
		}

		Ok(())
	}

	fn gather(
		&mut self,
		row: i64,
		column: i64,
		radius: f64,
		seen: &mut HashSet<(u32, u32)>,
		found: &mut Vec<Candidate>,
	) -> Result<()> {
		let Some(tile) = self.listed(row, column)? else {
			return Ok(());
		};

		for (owner, index) in tile.0.binned(tile.1) {
			if !seen.insert((owner, index)) {
				continue;
			}

			self.distance = f64::INFINITY;
			self.consider(owner, index as usize)?;

			if self.distance <= radius {
				found.push(Candidate {
					position: self.position(),
					bearing: bearing_at(&self.shape, self.fraction),
				});
			}
		}

		Ok(())
	}

	fn listed(&self, row: i64, column: i64) -> Result<Option<(Arc<Tile>, usize)>> {
		let Some((id, bin)) = self.h.tiles.grid().locate(row, column) else {
			return Ok(None);
		};

		Ok(self.h.tile(id)?.map(|tile| (tile, bin)))
	}

	fn consider(&mut self, owner: u32, index: usize) -> Result<()> {
		let tile = self.h.needed(owner)?;

		if !self.mode.allows(&tile.segment(index)) {
			return Ok(());
		}

		self.shape = self.h.shape(&tile, index)?;
		self.offer(&tile, index);

		Ok(())
	}

	fn offer(&mut self, tile: &Arc<Tile>, index: usize) {
		let (mut ax, mut ay) = self.flat.flat(self.shape[0]);
		let (mut walked, mut reached, mut closer) = (0.0, 0.0, false);

		for p in &self.shape[1..] {
			let (bx, by) = self.flat.flat(*p);
			let (x, y, along) = closest_to_origin((ax, ay), (bx, by));
			let piece = (bx - ax).hypot(by - ay);

			if x.hypot(y) < self.distance {
				(self.distance, self.east, self.north) = (x.hypot(y), x, y);
				(self.found, reached, closer) =
					(Some((Arc::clone(tile), index)), walked + along * piece, true);
			}

			walked += piece;
			(ax, ay) = (bx, by);
		}

		if closer {
			self.fraction = if walked > 0.0 { reached / walked } else { 0.0 };
		}
	}

	fn position(&self) -> Position {
		let (tile, index) = self.found.as_ref().expect("a road was found");
		let (road, point) =
			(describe(tile, &tile.segment(*index)), self.flat.point(self.east, self.north));

		Position {
			road,
			point,
			distance: self.distance,
			tile: tile.id,
			segment: *index,
			fraction: self.fraction,
		}
	}
}

pub fn describe(tile: &Tile, s: &Segment) -> Road {
	let cars = s.flags & (CAR_FORWARD | CAR_BACKWARD);
	let one_way = cars == CAR_FORWARD || cars == CAR_BACKWARD;

	Road {
		name: tile.name(s.name).to_string(),
		class: Class::stored(s.class),
		speed_limit: s.speed,
		one_way,
	}
}

fn reach(grid: Grid, p: Point, row: i64, column: i64, ring: i64) -> f64 {
	let size = grid.bin_size() as f64 / UNITS_PER_DEGREE;
	let (latitude, longitude) = (p.latitude + 90.0, p.longitude + 180.0);
	let south = latitude - (row - ring) as f64 * size;
	let north = (row + ring + 1) as f64 * size - latitude;
	let west = longitude - (column - ring) as f64 * size;
	let east = (column + ring + 1) as f64 * size - longitude;
	let shrink = p.latitude.to_radians().cos();

	south.min(north).min(west * shrink).min(east * shrink) * METERS_PER_DEGREE
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::testmap::{self, ELM_START, TEST_STREET_CENTIMETERS};

	fn holder() -> Holder {
		Holder::new(testmap::elm())
	}

	#[test]
	fn the_test_tile_is_the_one_the_builder_would_make() {
		assert_eq!(testmap::elm_tile(), 736070);
	}

	#[test]
	fn the_nearest_road_follows_the_bend() {
		let road = holder()
			.nearest(Point { latitude: 37.7612, longitude: -122.48 }, Mode::Any)
			.unwrap()
			.unwrap();
		let want = Road {
			name: "Elm Street".to_string(),
			class: Class::Residential,
			speed_limit: 40,
			one_way: true,
		};

		assert_eq!(road.road, want);
		assert!((road.distance - 0.0002 * METERS_PER_DEGREE).abs() <= 0.5, "{road:?}");
	}

	#[test]
	fn the_nearest_road_is_one_the_mode_may_use() {
		let (h, p) = (holder(), Point { latitude: 37.765, longitude: -122.4901 });
		let class = |mode| h.nearest(p, mode).unwrap().unwrap().road;

		assert_eq!((class(Mode::Any).class, class(Mode::Any).name.as_str()), (Class::Footway, ""));
		assert_eq!(class(Mode::Driving).name, "Elm Street");
		assert_eq!(class(Mode::Walking).class, Class::Footway);
	}

	#[test]
	fn nothing_is_nearest_past_the_search_limit_or_far_from_any_tile() {
		let h = holder();

		assert!(
			h.nearest(Point { latitude: 37.80, longitude: -122.49 }, Mode::Driving)
				.unwrap()
				.is_none()
		);
		assert!(h.nearest(Point { latitude: 10.0, longitude: 10.0 }, Mode::Any).unwrap().is_none());
	}

	#[test]
	fn candidates_are_the_roads_in_reach_nearest_first() {
		let h = holder();
		let near = crate::geometry::moved(ELM_START, 4.0, 10.0);
		let all = h.candidates(near, Mode::Any, 50.0).unwrap();

		assert_eq!(all.len(), 2);
		assert_eq!(
			(all[0].position.road.name.as_str(), all[1].position.road.name.as_str()),
			("", "Elm Street")
		);
		assert!((all[0].position.distance - 4.0).abs() <= 0.1, "{all:?}");
		assert!(all[0].bearing.abs() <= 0.5 || (all[0].bearing - 360.0).abs() <= 0.5, "{all:?}");

		let driving = h.candidates(near, Mode::Driving, 50.0).unwrap();
		assert_eq!(
			driving.iter().map(|c| c.position.road.name.as_str()).collect::<Vec<_>>(),
			["Elm Street"]
		);

		let far = crate::geometry::moved(ELM_START, 0.0, -200.0);
		assert!(h.candidates(far, Mode::Any, 50.0).unwrap().is_empty());
	}

	#[test]
	fn a_shape_runs_from_one_end_through_the_bends_to_the_other() {
		let h = holder();
		let tile = h.needed(testmap::elm_tile()).unwrap();
		let shape = h.shape(&tile, 0).unwrap();

		assert_eq!(shape, [ELM_START, testmap::ELM_BEND, testmap::ELM_END]);
		assert_eq!(tile.segment(0).meters, TEST_STREET_CENTIMETERS as f64 / 100.0);
	}

	#[test]
	fn driving_never_starts_on_an_island() {
		let mut island =
			Holder::new(testmap::elm()).needed(testmap::elm_tile()).unwrap().segment(0);
		island.flags = CAR_FORWARD | CAR_BACKWARD | ISLAND;

		assert!(!Mode::Driving.allows(&island));
		assert!(Mode::Any.allows(&island));
	}
}
