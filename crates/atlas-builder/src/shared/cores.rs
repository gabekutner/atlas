use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

pub fn each<T: Send>(count: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
	let cores = thread::available_parallelism().map_or(1, |n| n.get()).min(count).max(1);
	let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::with_capacity(count)));

	thread::scope(|scope| {
		for _ in 0..cores {
			scope.spawn(|| work(count, &job, &next, &done));
		}
	});

	let mut done = done.into_inner().unwrap();
	done.sort_by_key(|(at, _)| *at);

	done.into_iter().map(|(_, result)| result).collect()
}

fn work<T>(
	count: usize,
	job: &impl Fn(usize) -> T,
	next: &AtomicUsize,
	done: &Mutex<Vec<(usize, T)>>,
) {
	loop {
		let at = next.fetch_add(1, Ordering::Relaxed);
		if at >= count {
			return;
		}

		let result = job(at);
		done.lock().unwrap().push((at, result));
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn results_come_back_in_order() {
		assert_eq!(each(50, |at| at * 2), (0..50).map(|at| at * 2).collect::<Vec<usize>>());
		assert!(each(0, |at| at).is_empty());
	}
}
