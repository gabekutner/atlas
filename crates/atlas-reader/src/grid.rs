use crate::Point;

const HALF_TURN: i64 = 1_800_000_000;
const FULL_TURN: i64 = 3_600_000_000;
const UNITS_PER_DEGREE: f64 = 1e7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    size: i64,
    bins: i64,
}

impl Grid {
    pub fn new(size: u32, bins: u16) -> Grid {
        Grid { size: size as i64, bins: bins as i64 }
    }

    pub fn bins(self) -> i64 {
        self.bins
    }

    pub fn bin_size(self) -> i64 {
        self.size / self.bins
    }

    pub fn bin(self, point: Point) -> (i64, i64) {
        let latitude = (point.latitude * UNITS_PER_DEGREE).round() as i64;
        let longitude = (point.longitude * UNITS_PER_DEGREE).round() as i64;
        let row = ((latitude + HALF_TURN / 2) / self.bin_size()).min(self.bin_rows() - 1);
        let column = ((longitude + HALF_TURN) / self.bin_size()) % self.bin_columns();

        (row, column)
    }

    pub fn locate(self, row: i64, column: i64) -> Option<(u32, usize)> {
        if row < 0 || row >= self.bin_rows() {
            return None;
        }

        let column = column.rem_euclid(self.bin_columns());
        let tile = (row / self.bins) * (FULL_TURN / self.size) + column / self.bins;
        let bin = (row % self.bins) * self.bins + column % self.bins;

        Some((tile as u32, bin as usize))
    }

    pub fn around(self, point: Point, ring: i64) -> Vec<u32> {
        let (row, column) = self.bin(point);
        let (row, column) = (row / self.bins, column / self.bins);
        let mut tiles = Vec::new();

        for r in row - ring..=row + ring {
            for c in column - ring..=column + ring {
                let edge =
                    r == row - ring || r == row + ring || c == column - ring || c == column + ring;
                let found = self.locate(r * self.bins, c * self.bins);

                if let (true, Some((tile, _))) = (edge, found)
                    && !tiles.contains(&tile)
                {
                    tiles.push(tile);
                }
            }
        }

        tiles
    }

    fn bin_rows(self) -> i64 {
        HALF_TURN / self.bin_size()
    }

    fn bin_columns(self) -> i64 {
        FULL_TURN / self.bin_size()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        Grid::new(2_500_000, 50)
    }

    #[test]
    fn finds_the_tile_and_bin_a_point_is_in() {
        let point = Point { latitude: 37.7701, longitude: -122.4401 };
        let (row, column) = grid().bin(point);

        assert_eq!(grid().locate(row, column), Some((511 * 1440 + 230, 4 * 50 + 11)));
    }

    #[test]
    fn wraps_round_the_date_line_and_stops_at_the_poles() {
        let (row, column) = grid().bin(Point { latitude: 0.0, longitude: 179.999 });

        assert_eq!(grid().locate(row, column + 1).map(|(tile, _)| tile), Some(360 * 1440));
        assert_eq!(grid().locate(-1, 0), None);
        assert_eq!(grid().bin(Point { latitude: 90.0, longitude: 0.0 }).0, 719 * 50 + 49);
    }

    #[test]
    fn lists_the_tiles_in_a_ring() {
        let point = Point { latitude: 37.76, longitude: -122.49 };
        let here = 511 * 1440 + 230;

        assert_eq!(grid().around(point, 0), vec![here]);
        assert_eq!(grid().around(point, 1).len(), 8);
        assert!(!grid().around(point, 1).contains(&here));
    }
}
