use std::error::Error;
use std::fs;
use std::io::Result;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use atlas_bucket::Bucket;
use atlas_reader::LATEST;
use atlas_reader::manifest::{self, Manifest};

const WORKERS: usize = 8;
const REPORT_EVERY: usize = 1000;

struct Sender<'a> {
	bucket: &'a Bucket,
	dir: &'a Path,
	build: u64,
	names: &'a [String],
	next: AtomicUsize,
	failed: AtomicBool,
}

fn main() -> ExitCode {
	let args: Vec<String> = std::env::args().skip(1).collect();

	let [dir, bucket] = &args[..] else {
		eprintln!("usage: atlas-upload <tiles folder> <s3://bucket>");
		return ExitCode::from(2);
	};

	match upload(Path::new(dir), bucket) {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("{error}");
			ExitCode::FAILURE
		}
	}
}

fn upload(dir: &Path, named: &str) -> std::result::Result<(), Box<dyn Error>> {
	let missing =
		|error| format!("{error}: a tiles folder needs the manifest atlas-builder writes");
	let listed = Manifest::read(&fs::read(dir.join(manifest::NAME)).map_err(missing)?)?;
	let (bucket, build) = (Bucket::named(named)?, listed.build);
	let names: Vec<String> = listed.tiles.iter().map(|id| format!("{id}.tile")).collect();
	let (next, failed) = (AtomicUsize::new(0), AtomicBool::new(false));
	let sender = Sender { bucket: &bucket, dir, build, names: &names, next, failed };

	sender.send(manifest::NAME)?;

	std::thread::scope(|scope| {
		let workers: Vec<_> = (0..WORKERS).map(|_| scope.spawn(|| sender.work())).collect();
		let done = workers.into_iter().map(|worker| worker.join().expect("a worker finishes"));

		done.collect::<Result<Vec<()>>>()
	})?;

	bucket.write(LATEST, format!("{build}\n").as_bytes())?;
	println!("uploaded {} tiles to {named} as build {build}", names.len());

	Ok(())
}

impl Sender<'_> {
	fn work(&self) -> Result<()> {
		while !self.failed.load(Ordering::Relaxed) {
			let at = self.next.fetch_add(1, Ordering::Relaxed);
			let Some(name) = self.names.get(at) else {
				break;
			};

			if let Err(error) = self.send(name) {
				self.failed.store(true, Ordering::Relaxed);
				return Err(error);
			}

			if (at + 1).is_multiple_of(REPORT_EVERY) {
				println!("{} of {} tiles", at + 1, self.names.len());
			}
		}

		Ok(())
	}

	fn send(&self, name: &str) -> Result<()> {
		self.bucket.write(&format!("{}/{name}", self.build), &fs::read(self.dir.join(name))?)
	}
}
