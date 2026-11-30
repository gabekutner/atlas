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

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
	let args: Vec<String> = env::args().collect();

	if args.len() != 3 {
		eprintln!("usage: atlas-builder <extract.osm.pbf> <output-dir>");
		return ExitCode::FAILURE;
	}

	match build(&args[1], Path::new(&args[2])) {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("{error}");
			ExitCode::FAILURE
		}
	}
}

fn build(extract: &str, out: &Path) -> Result<()> {
	let work = out.join("work");
	fs::create_dir_all(&work)?;

	let built = run(extract, out, &work);
	fs::remove_dir_all(&work)?;

	built
}

fn run(extract: &str, out: &Path, work: &Path) -> Result<()> {
	let build = manifest::build_number();

	let roads = roads::build(extract, out, work, build)?;
	cells::build(out, build, &roads)?;
	drop(roads);

	let places = places::build(extract, out, work, build)?;
	println!("places:         {}, in {} tiles", places.places, places.tiles);
	memory::report("writing places");

	Ok(())
}
