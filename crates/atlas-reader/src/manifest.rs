use std::io::{Error, ErrorKind, Result};

pub const NAME: &str = "manifest";

const MAGIC: &[u8; 4] = b"RDBM";
const VERSION: u16 = 2;
const HEADER: usize = 24;

#[derive(Debug, PartialEq)]
pub struct Manifest {
    pub size: u32,
    pub bins: u16,
    pub build: u64,
    pub tiles: Vec<u32>,
}

impl Manifest {
    pub fn read(data: &[u8]) -> Result<Manifest> {
        if data.len() < HEADER || &data[0..4] != MAGIC {
            return Err(malformed("not an atlas manifest".to_string()));
        }

        let version = u16::from_le_bytes([data[4], data[5]]);
        if version != VERSION {
            return Err(malformed(format!("version {version}, want {VERSION}")));
        }

        let (bins, size, count) =
            (u16::from_le_bytes([data[6], data[7]]), u32_at(data, 8), u32_at(data, 12));
        if size == 0 || bins == 0 || size % bins as u32 != 0 {
            return Err(malformed(format!("tiles of {size} with {bins} bins a side")));
        }

        let want = HEADER + count as usize * 4;
        if data.len() != want {
            return Err(malformed(format!("{} bytes, want {want}", data.len())));
        }

        let build = u64::from_le_bytes(data[16..24].try_into().unwrap());
        let tiles = (0..count as usize).map(|i| u32_at(data, HEADER + i * 4)).collect();

        Ok(Manifest { size, bins, build, tiles })
    }
}

pub fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

pub fn malformed(reason: String) -> Error {
    Error::new(ErrorKind::InvalidData, reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn manifest(size: u32, bins: u16, build: u64, tiles: &[u32]) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(VERSION.to_le_bytes());
        out.extend(bins.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend((tiles.len() as u32).to_le_bytes());
        out.extend(build.to_le_bytes());

        for tile in tiles {
            out.extend(tile.to_le_bytes());
        }

        out
    }

    #[test]
    fn reads_the_tiles_a_build_holds() {
        let read = Manifest::read(&manifest(2_500_000, 50, 42, &[3, 7, 9])).unwrap();

        assert_eq!(read, Manifest { size: 2_500_000, bins: 50, build: 42, tiles: vec![3, 7, 9] });
    }

    #[test]
    fn refuses_what_is_not_a_manifest() {
        let mut wrong_version = manifest(2_500_000, 50, 42, &[3]);
        wrong_version[4] = 9;

        assert!(Manifest::read(b"not a manifest at all, honestly").is_err());
        assert!(Manifest::read(&wrong_version).is_err());
        assert!(Manifest::read(&manifest(2_500_000, 7, 42, &[3])).is_err());
        assert!(Manifest::read(&manifest(2_500_000, 50, 42, &[3])[..27]).is_err());
    }
}
