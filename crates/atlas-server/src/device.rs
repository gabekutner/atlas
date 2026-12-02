use std::io::{Error, ErrorKind, Result};
use std::sync::Arc;

use atlas_match::clean::{Cleaner, Limits, Reason, Report};
use atlas_match::network::Mode;
use atlas_match::tracking::{Tracker, Update};
use atlas_reader::Tiles;

const VERSION: u32 = 2;

pub struct Device {
	build: u64,
	cleaner: Cleaner,
	tracker: Tracker,
}

impl Device {
	pub fn new(tiles: Arc<Tiles>) -> Device {
		let build = tiles.build();
		let tracker = Tracker::new(tiles, Mode::Driving).expect("driving can always be tracked");

		Device { build, cleaner: Cleaner::new(Limits::default()), tracker }
	}

	pub fn load(tiles: Arc<Tiles>, data: &[u8]) -> Result<Device> {
		let (version, rest) = postcard::take_from_bytes::<u32>(data).map_err(unreadable)?;

		if version != VERSION {
			return Ok(Device::new(tiles));
		}

		let (build, cleaner, tracker): (u64, Cleaner, Vec<u8>) =
			postcard::from_bytes(rest).map_err(unreadable)?;

		if build != tiles.build() {
			return Ok(Device::new(tiles));
		}

		match Tracker::restore(Arc::clone(&tiles), &tracker)? {
			Some(tracker) => Ok(Device { build, cleaner, tracker }),
			None => Ok(Device::new(tiles)),
		}
	}

	pub fn report(&mut self, report: &Report) -> Result<std::result::Result<Update, Reason>> {
		match self.cleaner.clean(report) {
			Ok(fix) => self.tracker.add(&fix).map(Ok),
			Err(reason) => Ok(Err(reason)),
		}
	}

	pub fn save(&self) -> Vec<u8> {
		let saved = (VERSION, self.build, &self.cleaner, self.tracker.save());

		postcard::to_allocvec(&saved).expect("a device can always be saved")
	}
}

fn unreadable(error: postcard::Error) -> Error {
	Error::new(ErrorKind::InvalidData, format!("a saved device can't be read: {error}"))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::testing::along;

	#[test]
	fn a_loaded_device_remembers_the_reports_before() {
		let tiles = atlas_match::testmap::elm();
		let mut device = Device::new(Arc::clone(&tiles));
		device.report(&along(20.0, -5.0)).unwrap().unwrap();

		let mut loaded = Device::load(tiles, &device.save()).unwrap();
		let older = loaded.report(&along(10.0, -6.0)).unwrap();

		assert_eq!(older.err(), Some(Reason::OutOfOrder));
	}

	#[test]
	fn a_device_saved_on_another_build_of_the_map_starts_afresh() {
		let tiles = atlas_match::testmap::elm();
		let mut device = Device::new(Arc::clone(&tiles));
		device.report(&along(20.0, -5.0)).unwrap().unwrap();
		device.build += 1;

		let mut fresh = Device::load(tiles, &device.save()).unwrap();
		assert!(fresh.report(&along(10.0, -6.0)).unwrap().is_ok());
	}

	#[test]
	fn a_device_saved_by_another_version_starts_afresh() {
		let tiles = atlas_match::testmap::elm();
		let mut device = Device::new(Arc::clone(&tiles));
		device.report(&along(20.0, -5.0)).unwrap().unwrap();

		let mut data = device.save();
		data[0] = 99;

		let mut fresh = Device::load(tiles, &data).unwrap();
		assert!(fresh.report(&along(10.0, -6.0)).unwrap().is_ok());
	}
}
