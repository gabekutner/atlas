mod cells;
mod places;
mod read;
mod roads;
mod shared;

use std::env;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use shared::{manifest, memory};

const SORT_LIMIT: usize = 16_000_000;
const EXTRAS: [&str; 2] = ["cells", "places"];

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
	let args: Vec<String> = env::args().skip(1).collect();

	let Some((extract, out, extras)) = arguments(&args) else {
		eprintln!(
			"usage: atlas-builder <extract.osm.pbf> <output-dir> [--include=cells] [--include=places]"
		);
		return ExitCode::FAILURE;
	};

	match build(extract, out, &extras) {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("{error}");
			ExitCode::FAILURE
		}
	}
}

fn arguments(args: &[String]) -> Option<(&str, &Path, Vec<&str>)> {
	let [extract, out, flags @ ..] = args else {
		return None;
	};

	let extras: Vec<&str> =
		flags.iter().filter_map(|flag| flag.strip_prefix("--include=")).collect();

	if extras.len() != flags.len() || extras.iter().any(|extra| !EXTRAS.contains(extra)) {
		return None;
	}

	Some((extract, Path::new(out), extras))
}

fn build(extract: &str, out: &Path, extras: &[&str]) -> Result<()> {
	let work = out.join("work");
	fs::create_dir_all(&work)?;

	let built = run(extract, out, &work, extras);
	fs::remove_dir_all(&work)?;

	built
}

fn run(extract: &str, out: &Path, work: &Path, extras: &[&str]) -> Result<()> {
	let build = manifest::build_number();

	let roads = roads::build(extract, out, work, build)?;
	if extras.contains(&"cells") {
		cells::build(out, build, &roads)?;
	}
	drop(roads);

	if extras.contains(&"places") {
		let places = places::build(extract, out, work, build)?;
		println!("places:         {}, in {} tiles", places.places, places.tiles);
		memory::report("writing places");
	}

	Ok(())
}
