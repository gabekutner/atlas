use std::io::{Error, ErrorKind, Result};
use std::sync::Arc;

use atlas_reader::Tiles;

use super::place::{Last, Placement, TimedSpeed};
use super::rest::TimedPoint;
use super::route::Planned;
use super::{Step, Tracker};
use crate::network::Mode;
use crate::smooth::Smoother;

const VERSION: u32 = 1;

type Saved = (
	Mode,
	Vec<Step>,
	bool,
	f64,
	Smoother,
	Last,
	Option<Placement>,
	Option<f64>,
	Option<TimedSpeed>,
	Option<Planned>,
	Vec<TimedPoint>,
);

impl Tracker {
	pub fn save(&self) -> Vec<u8> {
		let saved = (
			VERSION,
			self.mode,
			&self.steps,
			self.anchored,
			self.seen,
			&self.smooth,
			&self.last,
			&self.placed,
			self.headed,
			self.before,
			&self.route,
			&self.recent,
		);

		postcard::to_allocvec(&saved).expect("a tracker can always be saved")
	}

	pub fn restore(tiles: Arc<Tiles>, data: &[u8]) -> Result<Option<Tracker>> {
		let (version, rest) = postcard::take_from_bytes::<u32>(data).map_err(unreadable)?;

		if version != VERSION {
			return Ok(None);
		}

		let saved: Saved = postcard::from_bytes(rest).map_err(unreadable)?;
		let (mode, steps, anchored, seen, smooth, last, placed, headed, before, route, recent) =
			saved;

		Ok(Some(Tracker {
			tiles,
			mode,
			steps,
			anchored,
			seen,
			smooth,
			last,
			placed,
			headed,
			before,
			route,
			recent,
		}))
	}
}

fn unreadable(error: postcard::Error) -> Error {
	Error::new(ErrorKind::InvalidData, format!("a saved tracker can't be read: {error}"))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::clean::Fix;
	use crate::testmap;
	use crate::tracking::tests::{along_elm, report, tracker_on};

	fn drive(i: usize) -> Fix {
		Fix {
			speed: Some(8.9),
			heading: Some(84.0),
			..report(along_elm(0.1 + 0.01 * i as f64), i as f64)
		}
	}

	#[test]
	fn a_restored_tracker_carries_on_as_if_it_never_stopped() {
		let tiles = testmap::elm();
		let (mut kept, mut saved) = (
			tracker_on(Arc::clone(&tiles), Mode::Driving),
			tracker_on(Arc::clone(&tiles), Mode::Driving),
		);

		for i in 0..20 {
			let restored = Tracker::restore(Arc::clone(&tiles), &saved.save()).unwrap();
			saved = restored.expect("the same version");

			let (a, b) = (kept.add(&drive(i)).unwrap(), saved.add(&drive(i)).unwrap());
			assert_eq!((a.now, a.settled), (b.now, b.settled), "report {i}");
		}
	}

	#[test]
	fn a_tracker_saved_by_another_version_is_not_restored() {
		let mut data = tracker_on(testmap::elm(), Mode::Driving).save();
		data[0] = 99;

		assert!(Tracker::restore(testmap::elm(), &data).unwrap().is_none());
		assert!(Tracker::restore(testmap::elm(), &[1, 255]).is_err());
	}
}
