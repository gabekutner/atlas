use std::time::{SystemTime, UNIX_EPOCH};

pub const NAME: &str = "manifest";

const MAGIC: &[u8; 4] = b"RDBM";
const VERSION: u16 = 2;

pub fn build_number() -> u64 {
	SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64
}

pub fn encode(build: u64, size: u32, bins_per_side: u16, tiles: &[u32]) -> Vec<u8> {
	let mut out = Vec::with_capacity(24 + tiles.len() * 4);
	out.extend(MAGIC);
	out.extend(VERSION.to_le_bytes());
	out.extend(bins_per_side.to_le_bytes());
	out.extend(size.to_le_bytes());
	out.extend((tiles.len() as u32).to_le_bytes());
	out.extend(build.to_le_bytes());

	for tile in tiles {
		out.extend(tile.to_le_bytes());
	}

	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn lists_the_tiles_after_a_header() {
		let manifest = encode(0x0102, 2_500_000, 50, &[7, 9]);

		assert_eq!(manifest.len(), 24 + 2 * 4);
		assert_eq!(&manifest[0..4], b"RDBM");
		assert_eq!(&manifest[4..8], &[2, 0, 50, 0]);
		assert_eq!(&manifest[8..12], &2_500_000u32.to_le_bytes());
		assert_eq!(&manifest[12..16], &[2, 0, 0, 0]);
		assert_eq!(&manifest[16..24], &[2, 1, 0, 0, 0, 0, 0, 0]);
		assert_eq!(&manifest[24..32], &[7, 0, 0, 0, 9, 0, 0, 0]);
	}

	#[test]
	fn two_builds_get_different_numbers() {
		let first = build_number();
		std::thread::sleep(std::time::Duration::from_millis(2));

		assert!(build_number() > first);
	}
}
