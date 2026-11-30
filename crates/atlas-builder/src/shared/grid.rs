pub const HALF_TURN: i64 = 1_800_000_000;
pub const FULL_TURN: i64 = 3_600_000_000;

#[derive(Clone, Copy)]
pub struct Grid {
	size: i64,
}

impl Grid {
	pub fn new(size: i64) -> Option<Grid> {
		if size <= 0 || HALF_TURN % size != 0 {
			return None;
		}

		Some(Grid { size })
	}

	pub fn tile(self, latitude: i32, longitude: i32) -> u32 {
		let row = ((latitude as i64 + HALF_TURN / 2) / self.size).min(self.rows() - 1);
		let column = ((longitude as i64 + HALF_TURN) / self.size) % self.columns();

		(row * self.columns() + column) as u32
	}

	pub fn corner(self, tile: u32) -> (f64, f64) {
		let row = tile as i64 / self.columns();
		let column = tile as i64 % self.columns();
		let latitude = row * self.size - HALF_TURN / 2;
		let longitude = column * self.size - HALF_TURN;

		(latitude as f64 / 1e7, longitude as f64 / 1e7)
	}

	pub fn size(self) -> u32 {
		self.size as u32
	}

	pub fn rows(self) -> i64 {
		HALF_TURN / self.size
	}

	pub fn columns(self) -> i64 {
		FULL_TURN / self.size
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn numbers_tiles_from_the_south_west() {
		let grid = Grid::new(2_500_000).unwrap();

		assert_eq!(grid.tile(-900_000_000, -1_800_000_000), 0);
		assert_eq!(grid.tile(0, 0), 360 * 1440 + 720);
		assert_eq!(grid.tile(377_700_000, -1_224_200_000), 511 * 1440 + 230);
		assert_eq!(grid.corner(511 * 1440 + 230), (37.75, -122.5));
	}

	#[test]
	fn handles_the_pole_and_the_date_line() {
		let grid = Grid::new(2_500_000).unwrap();

		assert_eq!(grid.tile(900_000_000, 0), 719 * 1440 + 720);
		assert_eq!(grid.tile(0, 1_800_000_000), grid.tile(0, -1_800_000_000));
	}

	#[test]
	fn refuses_sizes_that_do_not_divide_the_globe() {
		assert!(Grid::new(7_000_000).is_none());
		assert!(Grid::new(0).is_none());
	}
}
