mod details;
mod file;
mod nodes;
mod shapes;

use std::path::Path;

use crate::Result;
use crate::places::file::{Places, Written};
use crate::shared::grid::Grid;

const FOLDER: &str = "places";

const TILE_SIZE: i64 = 500_000;
const TABLE: &str = "place-points";

pub fn build(extract: &str, out: &Path, work: &Path, build: u64) -> Result<Written> {
	let grid = Grid::new(TILE_SIZE).ok_or("places tile size does not divide the globe evenly")?;
	let (table, mut places) = (work.join(TABLE), Places::create(work, grid)?);

	let areas = shapes::areas(extract)?;
	let mut outers: Vec<i64> = areas.outers.iter().flatten().copied().collect();
	outers.sort_unstable();
	outers.dedup();

	let wanted = shapes::wanted(extract, &outers, work)?;
	nodes::read(extract, wanted, &table, &mut places)?;
	shapes::middles(extract, &table, areas, &outers, &mut places)?;

	places.write(&out.join(FOLDER), build)
}
