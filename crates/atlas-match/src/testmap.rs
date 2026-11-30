use std::collections::HashMap;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use atlas_reader::Tiles;
use atlas_reader::grid::Grid;

use crate::Point;
use crate::geometry::{bearing, between, meters, moved};

pub const TRACK_START: f64 = 1_794_916_800.0;
pub const TRACE_START: f64 = 1_794_261_600.0;
pub const TEST_STREET_CENTIMETERS: u32 = 177_416;
pub const TEST_FOOTWAY_CENTIMETERS: u32 = 111_319;
pub const NORTH: f64 = 0.0;

pub const ELM_START: Point = Point { latitude: 37.76, longitude: -122.49 };
pub const ELM_BEND: Point = Point { latitude: 37.761, longitude: -122.48 };
pub const ELM_END: Point = Point { latitude: 37.76, longitude: -122.47 };
pub const OAK_END: Point = Point { latitude: 37.77, longitude: -122.47 };

pub const CORNER_A: Point = Point { latitude: 40.750, longitude: -111.850 };
pub const CORNER_B: Point = Point { latitude: 40.751, longitude: -111.850 };
pub const CORNER_C: Point = Point { latitude: 40.751, longitude: -111.849 };
pub const CORNER_D: Point = Point { latitude: 40.750, longitude: -111.849 };

pub const LADDER_A: Point = Point { latitude: 40.7500, longitude: -111.8500 };
pub const LADDER_B: Point = Point { latitude: 40.7520, longitude: -111.8500 };
pub const LADDER_C: Point = Point { latitude: 40.7520, longitude: -111.8495 };
pub const LADDER_D: Point = Point { latitude: 40.7500, longitude: -111.8495 };

const SIZE: u32 = 2_500_000;
const BINS: u16 = 50;
const BUILD: u64 = 0xb1d;
const NO_NAME: u32 = u32::MAX;
const AT_END: u32 = 1 << 31;
const CAR_FORWARD: u8 = 1;
const CAR_BOTH: u8 = 3;
const FOOT: u8 = 4;
const PRIMARY: u8 = 2;
const RESIDENTIAL: u8 = 6;
const SERVICE: u8 = 8;
const FOOTWAY: u8 = 10;
const TRAFFIC_LIGHT: u8 = 1;
const STOP_SIGN: u8 = 2;
const GIVE_WAY: u8 = 3;

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Default)]
pub struct Street {
	pub from: usize,
	pub to: usize,
	pub name: &'static str,
	pub one_way: bool,
	pub give_way: bool,
	pub light: bool,
	pub major: bool,
	pub service: bool,
}

#[derive(Clone, Copy)]
pub struct Ban {
	pub from: usize,
	pub via: usize,
	pub to: usize,
}

pub fn near_a() -> Point {
	between(CORNER_A, CORNER_B, 0.2)
}

pub fn near_d() -> Point {
	between(CORNER_C, CORNER_D, 0.8)
}

pub fn ladder_at(east: f64, north: f64) -> Point {
	moved(LADDER_A, east, north)
}

pub fn passes_near(line: &[Point], p: Point) -> bool {
	line.iter().any(|q| meters(*q, p) < 1.0)
}

pub fn block_streets() -> Vec<Street> {
	let west = Street { from: 0, to: 1, name: "West", ..Street::default() };
	let north = Street { from: 1, to: 2, name: "North", ..Street::default() };
	let east = Street { from: 2, to: 3, name: "East", ..Street::default() };
	let south = Street { from: 3, to: 0, name: "South", one_way: true, ..Street::default() };

	vec![west, north, east, south]
}

pub fn block(bans: &[Ban]) -> Arc<Tiles> {
	network(&[CORNER_A, CORNER_B, CORNER_C, CORNER_D], &block_streets(), bans)
}

pub fn ladder() -> Arc<Tiles> {
	let west = Street { from: 0, to: 1, name: "West", ..Street::default() };
	let north = Street { from: 1, to: 2, name: "North", ..Street::default() };
	let east = Street { from: 3, to: 2, name: "East", ..Street::default() };
	let south = Street { from: 0, to: 3, name: "South", ..Street::default() };

	network(&[LADDER_A, LADDER_B, LADDER_C, LADDER_D], &[west, north, east, south], &[])
}

pub fn elm_tile() -> u32 {
	tile_of(ELM_START)
}

pub fn elm() -> Arc<Tiles> {
	let here = elm_tile();
	let (elm, oak) = ("Elm Street", "Oak Street");
	let mut data =
		header(here, [4, 3, 1, (4 + elm.len() + oak.len()) as u32, 3 * cells(), 6, 2, 0]);

	points(&mut data, &[(377_600_000, -1_224_900_000), (377_600_000, -1_224_700_000)]);
	points(&mut data, &[(377_700_000, -1_224_900_000), (377_700_000, -1_224_700_000)]);
	segment(
		&mut data,
		[0, here, 1, 0, 0],
		[RESIDENTIAL, CAR_FORWARD | FOOT, 40],
		[TEST_STREET_CENTIMETERS, 0],
		[59, 69],
	);
	segment(
		&mut data,
		[0, here, 2, 1, NO_NAME],
		[FOOTWAY, FOOT, 0],
		[TEST_FOOTWAY_CENTIMETERS, 2],
		[0, 0],
	);
	let oak_at = 2 + elm.len() as u32;
	segment(
		&mut data,
		[1, here, 3, 1, oak_at],
		[RESIDENTIAL, CAR_BOTH | FOOT, 0],
		[TEST_FOOTWAY_CENTIMETERS, 2],
		[0, 0],
	);
	points(&mut data, &[(377_610_000, -1_224_800_000)]);
	control(&mut data, 0.5, TRAFFIC_LIGHT, 3);
	control(&mut data, 1.0, STOP_SIGN, 1);
	name(&mut data, elm);
	name(&mut data, oak);
	words(&mut data, &(0..=cells()).map(|bin| 3 * bin).collect::<Vec<_>>());
	(0..cells()).for_each(|_| words(&mut data, &[here, 0, here, 1, here, 2]));
	words(&mut data, &[0, 2, 4, 5, 6]);
	words(
		&mut data,
		&[here, 0, here, 1, here, AT_END, here, 2, here, 1 | AT_END, here, 2 | AT_END],
	);

	write(&[(here, data)])
}

pub fn network(junctions: &[Point], streets: &[Street], bans: &[Ban]) -> Arc<Tiles> {
	let here = tile_of(junctions[0]);
	assert!(
		junctions.iter().all(|j| tile_of(*j) == here),
		"every intersection must be in one tile"
	);

	let (names, offsets) = pack_names(streets);
	let signs: Vec<Vec<(f64, u8, u8)>> = streets.iter().map(signs_of).collect();
	let links = links_at(junctions.len(), streets);
	let (count, entries) = (streets.len() as u32, streets.len() as u32 * cells());
	let sign_count = signs.iter().map(Vec::len).sum::<usize>() as u32;
	let mut data = header(
		here,
		[
			junctions.len() as u32,
			count,
			0,
			names.len() as u32,
			entries,
			2 * count,
			sign_count,
			bans.len() as u32,
		],
	);

	for j in junctions {
		points(
			&mut data,
			&[((j.latitude * 1e7).round() as i32, (j.longitude * 1e7).round() as i32)],
		);
	}

	let mut first_sign = 0;
	for (i, s) in streets.iter().enumerate() {
		let (class, limit) = if s.major {
			(PRIMARY, 40)
		} else if s.service {
			(SERVICE, 20)
		} else {
			(RESIDENTIAL, 30)
		};
		let flags = if s.one_way { CAR_FORWARD } else { CAR_BOTH } | FOOT;
		let (length, heading) = (centimeters(junctions, s), heading(junctions, s));

		segment(
			&mut data,
			[s.from as u32, here, s.to as u32, 0, offsets[i]],
			[class, flags, limit],
			[length, first_sign],
			[heading, heading],
		);
		first_sign += signs[i].len() as u32;
	}

	signs.iter().flatten().for_each(|(share, kind, ways)| control(&mut data, *share, *kind, *ways));
	data.extend(names);
	words(&mut data, &(0..=cells()).map(|bin| count * bin).collect::<Vec<_>>());
	(0..cells()).for_each(|_| (0..count).for_each(|i| words(&mut data, &[here, i])));

	let mut offset = 0;
	for at in &links {
		words(&mut data, &[offset]);
		offset += at.len() as u32;
	}

	words(&mut data, &[offset]);
	links.iter().flatten().for_each(|link| words(&mut data, &[here, *link]));

	for [via, from, to] in turns_for(streets, bans) {
		words(&mut data, &[via, here, from, here, to]);
	}

	write(&[(here, data)])
}

fn write(tiles: &[(u32, Vec<u8>)]) -> Arc<Tiles> {
	let folder = FOLDERS.fetch_add(1, Ordering::Relaxed);
	let dir = std::env::temp_dir().join(format!("atlas-match-{}-{folder}", std::process::id()));
	fs::create_dir_all(&dir).unwrap();

	let mut ids: Vec<u32> = tiles.iter().map(|(id, _)| *id).collect();
	ids.sort();

	for (id, data) in tiles {
		fs::write(dir.join(format!("{id}.tile")), data).unwrap();
	}

	let mut listing = b"RDBM".to_vec();
	listing.extend(2u16.to_le_bytes());
	listing.extend(BINS.to_le_bytes());
	words(&mut listing, &[SIZE, ids.len() as u32]);
	listing.extend(BUILD.to_le_bytes());
	words(&mut listing, &ids);
	fs::write(dir.join("manifest"), listing).unwrap();

	Arc::new(Tiles::open(&dir, Duration::from_secs(60)).unwrap())
}

fn tile_of(p: Point) -> u32 {
	let grid = Grid::new(SIZE, BINS);
	let (row, column) = grid.bin(p);

	grid.locate(row, column).unwrap().0
}

fn cells() -> u32 {
	BINS as u32 * BINS as u32
}

fn header(id: u32, counts: [u32; 8]) -> Vec<u8> {
	let mut data = b"RDBK".to_vec();
	data.extend(11u16.to_le_bytes());
	data.extend(BINS.to_le_bytes());
	words(&mut data, &[id, SIZE]);
	words(&mut data, &counts);

	data
}

fn words(data: &mut Vec<u8>, values: &[u32]) {
	values.iter().for_each(|value| data.extend(value.to_le_bytes()));
}

fn points(data: &mut Vec<u8>, points: &[(i32, i32)]) {
	points.iter().for_each(|(a, b)| words(data, &[*a as u32, *b as u32]));
}

fn segment(data: &mut Vec<u8>, ends: [u32; 5], kind: [u8; 3], sizes: [u32; 2], headings: [u8; 2]) {
	words(data, &ends);
	data.extend([kind[0], kind[1], kind[2], 0]);
	words(data, &sizes);
	data.extend([headings[0], headings[1], 0, 0]);
}

fn control(data: &mut Vec<u8>, share: f64, kind: u8, ways: u8) {
	words(data, &[(share * 1e9).round() as u32]);
	data.extend([kind, ways, 0, 0]);
}

fn name(data: &mut Vec<u8>, name: &str) {
	data.extend((name.len() as u16).to_le_bytes());
	data.extend(name.as_bytes());
}

fn centimeters(junctions: &[Point], s: &Street) -> u32 {
	(meters(junctions[s.from], junctions[s.to]) * 100.0).round() as u32
}

fn heading(junctions: &[Point], s: &Street) -> u8 {
	((bearing(junctions[s.from], junctions[s.to]) * 256.0 / 360.0).round() as u32 & 255) as u8
}

fn signs_of(s: &Street) -> Vec<(f64, u8, u8)> {
	let give_way = s.give_way.then_some((0.5, GIVE_WAY, 3));
	let light = s.light.then_some((1.0, TRAFFIC_LIGHT, 1));

	give_way.into_iter().chain(light).collect()
}

fn pack_names(streets: &[Street]) -> (Vec<u8>, Vec<u32>) {
	let (mut names, mut placed) = (Vec::new(), HashMap::new());
	let mut offsets = Vec::new();

	for s in streets {
		if s.name.is_empty() {
			offsets.push(NO_NAME);
			continue;
		}

		let at = *placed.entry(s.name).or_insert_with(|| {
			let at = names.len() as u32;
			name(&mut names, s.name);

			at
		});

		offsets.push(at);
	}

	(names, offsets)
}

fn links_at(junctions: usize, streets: &[Street]) -> Vec<Vec<u32>> {
	let mut links = vec![Vec::new(); junctions];

	for (i, s) in streets.iter().enumerate() {
		links[s.from].push(i as u32);
		links[s.to].push(i as u32 | AT_END);
	}

	links
}

fn turns_for(streets: &[Street], bans: &[Ban]) -> Vec<[u32; 3]> {
	let between = |a: usize, b: usize| {
		let joins = |s: &Street| (s.from == a && s.to == b) || (s.from == b && s.to == a);

		streets.iter().position(joins).expect("no street joins those intersections") as u32
	};

	let mut turns: Vec<[u32; 3]> =
		bans.iter().map(|b| [b.via as u32, between(b.via, b.from), between(b.via, b.to)]).collect();
	turns.sort();

	turns
}
