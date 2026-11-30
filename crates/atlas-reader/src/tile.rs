use std::io::Result;
use std::ops::Range;

use crate::Point;
use crate::manifest::{malformed, u32_at};

pub const CAR_FORWARD: u8 = 1;
pub const CAR_BACKWARD: u8 = 2;
pub const FOOT: u8 = 4;
pub const ISLAND: u8 = 8;

const MAGIC: &[u8; 4] = b"RDBK";
const VERSION: u16 = 11;
const HEADER: usize = 48;
const POINT: usize = 8;
const SEGMENT: usize = 36;
const CONTROL: usize = 8;
const OFFSET: usize = 4;
const ENTRY: usize = 8;
const TURN: usize = 20;
const SHARE_UNITS: f64 = 1e9;
const NO_NAME: u32 = u32::MAX;
const AT_END: u32 = 1 << 31;
const UNITS_PER_DEGREE: f64 = 1e7;

pub struct Tile {
    pub id: u32,
    data: Vec<u8>,
    junctions: usize,
    segments: usize,
    bends: usize,
    names: usize,
    bins: usize,
    entries: usize,
    links: usize,
    controls: usize,
    turns: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub from: u32,
    pub to_tile: u32,
    pub to: u32,
    pub name: u32,
    pub class: u8,
    pub flags: u8,
    pub speed: u8,
    pub meters: f64,
    pub leaves: f64,
    pub arrives: f64,
    bends: usize,
    controls: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    pub kind: u8,
    pub share: f64,
    pub forward: bool,
    pub backward: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub tile: u32,
    pub segment: u32,
    pub ends: bool,
}

impl Tile {
    pub fn open(data: Vec<u8>) -> Result<Tile> {
        if data.len() < HEADER || &data[0..4] != MAGIC {
            return Err(malformed("not an atlas road tile".to_string()));
        }

        let version = u16::from_le_bytes([data[4], data[5]]);
        if version != VERSION {
            return Err(malformed(format!("road tile version {version}, want {VERSION}")));
        }

        let [size, junctions, segments, bends, names, entries, links, controls, turns] =
            std::array::from_fn(|i| u32_at(&data, 12 + i * 4) as usize);
        let (id, bins) = (u32_at(&data, 8), u16::from_le_bytes([data[6], data[7]]) as usize);

        if bins == 0 || size % bins != 0 {
            return Err(malformed(format!("road tile with {bins} bins a side")));
        }

        let tile = Tile {
            id,
            data,
            junctions,
            segments,
            bends,
            names,
            bins,
            entries,
            links,
            controls,
            turns,
        };
        let want = tile.turns_start() + turns * TURN;
        if tile.data.len() != want {
            return Err(malformed(format!("road tile of {} bytes, want {want}", tile.data.len())));
        }

        Ok(tile)
    }

    pub fn size(&self) -> usize {
        self.data.len()
    }

    pub fn junctions(&self) -> usize {
        self.junctions
    }

    pub fn segments(&self) -> usize {
        self.segments
    }

    pub fn junction(&self, i: usize) -> Point {
        point_at(&self.data, HEADER + i * POINT)
    }

    pub fn segment(&self, i: usize) -> Segment {
        let (data, at) = (&self.data, self.segments_start() + i * SEGMENT);
        let (from, to_tile, to) = (u32_at(data, at), u32_at(data, at + 4), u32_at(data, at + 8));
        let (bends, name) = (u32_at(data, at + 12) as usize, u32_at(data, at + 16));
        let (class, flags, speed) = (data[at + 20], data[at + 21], data[at + 22]);
        let (meters, controls) =
            (u32_at(data, at + 24) as f64 / 100.0, u32_at(data, at + 28) as usize);
        let (leaves, arrives) = (degrees(data[at + 32]), degrees(data[at + 33]));

        Segment {
            from,
            to_tile,
            to,
            name,
            class,
            flags,
            speed,
            meters,
            leaves,
            arrives,
            bends,
            controls,
        }
    }

    pub fn bends(&self, segment: usize) -> impl Iterator<Item = Point> + '_ {
        let end =
            if segment + 1 < self.segments { self.segment(segment + 1).bends } else { self.bends };
        let start = self.bends_start();

        (self.segment(segment).bends..end).map(move |b| point_at(&self.data, start + b * POINT))
    }

    pub fn controls(&self, segment: usize) -> impl Iterator<Item = Control> + '_ {
        let end = if segment + 1 < self.segments {
            self.segment(segment + 1).controls
        } else {
            self.controls
        };

        (self.segment(segment).controls..end).map(|c| self.control(c))
    }

    pub fn name(&self, offset: u32) -> &str {
        if offset == NO_NAME {
            return "";
        }

        let at = self.names_start() + offset as usize;
        let length = u16::from_le_bytes([self.data[at], self.data[at + 1]]) as usize;

        std::str::from_utf8(&self.data[at + 2..at + 2 + length]).unwrap_or("")
    }

    pub fn binned(&self, bin: usize) -> impl Iterator<Item = (u32, u32)> + '_ {
        let range = self.range(self.bin_offsets_start(), bin);
        let start = self.bin_entries_start();

        range.map(move |e| {
            (u32_at(&self.data, start + e * ENTRY), u32_at(&self.data, start + e * ENTRY + 4))
        })
    }

    pub fn links(&self, junction: usize) -> impl Iterator<Item = Link> + '_ {
        let range = self.range(self.link_offsets_start(), junction);
        let start = self.links_start();

        range.map(move |l| self.link(start + l * ENTRY))
    }

    pub fn banned(&self, junction: u32, from: (u32, u32), to: (u32, u32)) -> bool {
        let wanted = [junction, from.0, from.1, to.0, to.1];
        let (mut low, mut high) = (0, self.turns);

        while low < high {
            let middle = (low + high) / 2;

            match self.turn(middle).cmp(&wanted) {
                std::cmp::Ordering::Equal => return true,
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
            }
        }

        false
    }

    fn turn(&self, i: usize) -> [u32; 5] {
        let at = self.turns_start() + i * TURN;

        std::array::from_fn(|part| u32_at(&self.data, at + part * 4))
    }

    fn control(&self, i: usize) -> Control {
        let at = self.controls_start() + i * CONTROL;
        let (share, kind, facing) =
            (u32_at(&self.data, at) as f64 / SHARE_UNITS, self.data[at + 4], self.data[at + 5]);

        Control { kind, share, forward: facing & 1 != 0, backward: facing & 2 != 0 }
    }

    fn link(&self, at: usize) -> Link {
        let (tile, packed) = (u32_at(&self.data, at), u32_at(&self.data, at + 4));

        Link { tile, segment: packed & !AT_END, ends: packed & AT_END != 0 }
    }

    fn range(&self, offsets: usize, key: usize) -> Range<usize> {
        let at = offsets + key * OFFSET;

        u32_at(&self.data, at) as usize..u32_at(&self.data, at + OFFSET) as usize
    }

    fn segments_start(&self) -> usize {
        HEADER + self.junctions * POINT
    }

    fn bends_start(&self) -> usize {
        self.segments_start() + self.segments * SEGMENT
    }

    fn controls_start(&self) -> usize {
        self.bends_start() + self.bends * POINT
    }

    fn names_start(&self) -> usize {
        self.controls_start() + self.controls * CONTROL
    }

    fn bin_offsets_start(&self) -> usize {
        self.names_start() + self.names
    }

    fn bin_entries_start(&self) -> usize {
        self.bin_offsets_start() + (self.bins * self.bins + 1) * OFFSET
    }

    fn link_offsets_start(&self) -> usize {
        self.bin_entries_start() + self.entries * ENTRY
    }

    fn links_start(&self) -> usize {
        self.link_offsets_start() + (self.junctions + 1) * OFFSET
    }

    fn turns_start(&self) -> usize {
        self.links_start() + self.links * ENTRY
    }
}

fn degrees(stored: u8) -> f64 {
    stored as f64 * 360.0 / 256.0
}

fn point_at(data: &[u8], at: usize) -> Point {
    let (latitude, longitude) = (u32_at(data, at) as i32, u32_at(data, at + 4) as i32);

    Point {
        latitude: latitude as f64 / UNITS_PER_DEGREE,
        longitude: longitude as f64 / UNITS_PER_DEGREE,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn tile(id: u32) -> Vec<u8> {
        let (junctions, bins) =
            ([(377_500_000i32, -1_224_500_000i32), (377_510_000, -1_224_500_000)], 2u16);
        let (both_ways, one_way) =
            (u32::from_le_bytes([6, 7, 40, 0]), u32::from_le_bytes([6, 3, 0, 0]));
        let headings = u32::from_le_bytes([0, 64, 0, 0]);
        let segments = [
            [0, id, 1, 0, 0, both_ways, 12_345, 0, headings],
            [1, id, 0, 1, NO_NAME, one_way, 500, 0, 0],
        ];
        let bend = (377_505_000i32, -1_224_501_000i32);
        let control = (250_000_000u32, [1u8, 3, 0, 0]);
        let name = [&3u16.to_le_bytes()[..], b"Elm"].concat();
        let bin_offsets = [0u32, 1, 1, 1, 2];
        let bin_entries = [(id, 0u32), (id, 1)];
        let link_offsets = [0u32, 1, 2];
        let links = [(id, 0u32), (id, AT_END)];
        let turns = [[0u32, id, 0, id, 1]];

        let mut out = MAGIC.to_vec();
        out.extend(VERSION.to_le_bytes());
        out.extend(bins.to_le_bytes());
        let counts = [id, 2_500_000, 2, 2, 1, name.len() as u32, 2, 2, 1, 1];
        counts.iter().for_each(|count| out.extend(count.to_le_bytes()));
        junctions.iter().for_each(|(a, b)| out.extend([a.to_le_bytes(), b.to_le_bytes()].concat()));
        segments.iter().flatten().for_each(|word| out.extend(word.to_le_bytes()));
        out.extend([bend.0.to_le_bytes(), bend.1.to_le_bytes()].concat());
        out.extend(control.0.to_le_bytes());
        out.extend(control.1);
        out.extend(&name);
        bin_offsets.iter().for_each(|offset| out.extend(offset.to_le_bytes()));
        bin_entries
            .iter()
            .for_each(|(a, b)| out.extend([a.to_le_bytes(), b.to_le_bytes()].concat()));
        link_offsets.iter().for_each(|offset| out.extend(offset.to_le_bytes()));
        links.iter().for_each(|(a, b)| out.extend([a.to_le_bytes(), b.to_le_bytes()].concat()));
        turns.iter().flatten().for_each(|word| out.extend(word.to_le_bytes()));

        out
    }

    #[test]
    fn reads_intersections_and_segments() {
        let tile = Tile::open(tile(5)).unwrap();
        let first = tile.segment(0);

        assert_eq!((tile.id, tile.junctions(), tile.segments()), (5, 2, 2));
        assert_eq!(tile.junction(1), Point { latitude: 37.751, longitude: -122.45 });
        assert_eq!((first.from, first.to_tile, first.to), (0, 5, 1));
        assert_eq!((first.class, first.flags, first.speed, first.meters), (6, 7, 40, 123.45));
        assert_eq!((first.leaves, first.arrives), (0.0, 90.0));
        assert_eq!(tile.name(first.name), "Elm");
        assert_eq!(tile.name(tile.segment(1).name), "");
    }

    #[test]
    fn reads_each_segments_bends_and_controls() {
        let tile = Tile::open(tile(5)).unwrap();
        let light = Control { kind: 1, share: 0.25, forward: true, backward: true };

        assert_eq!(
            tile.bends(0).collect::<Vec<_>>(),
            vec![Point { latitude: 37.7505, longitude: -122.4501 }]
        );
        assert_eq!(tile.bends(1).count(), 0);
        assert_eq!(tile.controls(0).count(), 0);
        assert_eq!(tile.controls(1).collect::<Vec<_>>(), vec![light]);
    }

    #[test]
    fn finds_segments_by_bin_and_by_intersection() {
        let tile = Tile::open(tile(5)).unwrap();
        let start = Link { tile: 5, segment: 0, ends: false };
        let end = Link { tile: 5, segment: 0, ends: true };

        assert_eq!(tile.binned(0).collect::<Vec<_>>(), vec![(5, 0)]);
        assert_eq!(tile.binned(1).count(), 0);
        assert_eq!(tile.binned(3).collect::<Vec<_>>(), vec![(5, 1)]);
        assert_eq!(tile.links(0).collect::<Vec<_>>(), vec![start]);
        assert_eq!(tile.links(1).collect::<Vec<_>>(), vec![end]);
    }

    #[test]
    fn knows_which_turns_are_banned() {
        let tile = Tile::open(tile(5)).unwrap();

        assert!(tile.banned(0, (5, 0), (5, 1)));
        assert!(!tile.banned(0, (5, 1), (5, 0)));
    }

    #[test]
    fn refuses_what_is_not_a_road_tile() {
        let mut short = tile(5);
        short.pop();

        assert!(Tile::open(b"RDBM".repeat(20)).is_err());
        assert!(Tile::open(short).is_err());
    }
}
