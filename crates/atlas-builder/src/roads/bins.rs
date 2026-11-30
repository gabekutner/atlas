use crate::read::points::Point;
use crate::shared::grid::{FULL_TURN, Grid, HALF_TURN};

pub const PER_SIDE: i64 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
	pub tile: u32,
	pub bin: u32,
}

#[derive(Clone, Copy)]
pub struct Bins {
	grid: Grid,
	size: i64,
}

impl Bins {
	pub fn new(grid: Grid) -> Option<Bins> {
		if grid.size() as i64 % PER_SIDE != 0 {
			return None;
		}

		Some(Bins { grid, size: grid.size() as i64 / PER_SIDE })
	}

	pub fn touched(self, a: Point, b: Point, cells: &mut Vec<Cell>) {
		let (ax, ay) = (a.longitude as i64 + HALF_TURN, a.latitude as i64 + HALF_TURN / 2);
		let (bx, by) =
			(unwrapped(ax, b.longitude as i64 + HALF_TURN), b.latitude as i64 + HALF_TURN / 2);
		let last_row = self.grid.rows() * PER_SIDE - 1;

		for row in (ay.min(by) / self.size).min(last_row)..=(ay.max(by) / self.size).min(last_row) {
			for column in ax.min(bx).div_euclid(self.size)..=ax.max(bx).div_euclid(self.size) {
				if crosses([ax, ay, bx, by], column * self.size, row * self.size, self.size) {
					cells.push(self.cell(row, column));
				}
			}
		}
	}

	fn cell(self, row: i64, column: i64) -> Cell {
		let column = column.rem_euclid(self.grid.columns() * PER_SIDE);
		let tile = (row / PER_SIDE) * self.grid.columns() + column / PER_SIDE;
		let bin = (row % PER_SIDE) * PER_SIDE + column % PER_SIDE;

		Cell { tile: tile as u32, bin: bin as u32 }
	}
}

fn unwrapped(ax: i64, bx: i64) -> i64 {
	if bx - ax > HALF_TURN {
		return bx - FULL_TURN;
	}

	if ax - bx > HALF_TURN {
		return bx + FULL_TURN;
	}

	bx
}

fn crosses(line: [i64; 4], left: i64, bottom: i64, size: i64) -> bool {
	let [ax, ay, bx, by] = line.map(|value| value as f64);
	let (left, bottom, size) = (left as f64, bottom as f64, size as f64);
	let (west, east) = ((ax - bx, ax - left), (bx - ax, left + size - ax));
	let (south, north) = ((ay - by, ay - bottom), (by - ay, bottom + size - ay));
	let (mut enter, mut leave) = (0.0f64, 1.0f64);

	for (step, room) in [west, east, south, north] {
		if step == 0.0 && room < 0.0 {
			return false;
		}

		if step < 0.0 {
			enter = enter.max(room / step);
		}

		if step > 0.0 {
			leave = leave.min(room / step);
		}
	}

	enter <= leave
}

#[cfg(test)]
mod tests {
	use super::*;

	const BIN: i32 = 50_000;

	fn touched(a: (i32, i32), b: (i32, i32)) -> Vec<Cell> {
		let bins = Bins::new(Grid::new(2_500_000).unwrap()).unwrap();
		let mut cells = Vec::new();
		bins.touched(Point::plain(a.0, a.1), Point::plain(b.0, b.1), &mut cells);
		cells.sort();

		cells
	}

	fn bins_of(cells: &[Cell]) -> Vec<u32> {
		cells.iter().map(|cell| cell.bin).collect()
	}

	#[test]
	fn a_short_line_stays_in_one_bin() {
		let cells = touched((10_000, 10_000), (20_000, 30_000));
		assert_eq!(cells, vec![Cell { tile: 360 * 1440 + 720, bin: 0 }]);
	}

	#[test]
	fn a_line_heading_east_touches_each_bin_it_passes() {
		let cells = touched((10_000, 10_000), (10_000, 2 * BIN + 10_000));
		assert_eq!(bins_of(&cells), vec![0, 1, 2]);
	}

	#[test]
	fn a_diagonal_skips_the_bins_it_only_goes_around() {
		let cells = touched((10_000, 10_000), (2 * BIN + 20_000, 2 * BIN + 40_000));
		assert_eq!(bins_of(&cells), vec![0, 1, 51, 52, 102]);
	}

	#[test]
	fn a_line_into_the_next_tile_lists_bins_in_both() {
		let cells = touched((10_000, 2_490_000), (10_000, 2_510_000));
		let here = 360 * 1440 + 720;
		assert_eq!(cells, vec![Cell { tile: here, bin: 49 }, Cell { tile: here + 1, bin: 0 }]);
	}

	#[test]
	fn a_line_over_the_date_line_goes_the_short_way() {
		let cells = touched((10_000, 1_799_990_000), (10_000, -1_799_990_000));
		let row = 360 * 1440;
		assert_eq!(cells, vec![Cell { tile: row, bin: 0 }, Cell { tile: row + 1439, bin: 49 }]);
	}
}
