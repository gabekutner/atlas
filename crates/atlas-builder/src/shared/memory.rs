use std::fs;

pub fn report(after: &str) {
	let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
	let (peak, own) = (megabytes(&status, "VmHWM:"), megabytes(&status, "RssAnon:"));

	if peak > 0 {
		println!("  peak memory {peak} MB, own memory now {own} MB, after {after}");
	}
}

fn megabytes(status: &str, field: &str) -> u64 {
	let value = status.lines().find_map(|line| line.strip_prefix(field)).unwrap_or_default();
	let kilobytes: u64 = value.trim().trim_end_matches("kB").trim().parse().unwrap_or_default();

	kilobytes / 1024
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn reads_a_field_in_megabytes() {
		let status = "Name:\tatlas\nVmHWM:\t  204800 kB\nRssAnon:\t  1024 kB\n";

		assert_eq!(megabytes(status, "VmHWM:"), 200);
		assert_eq!(megabytes(status, "RssAnon:"), 1);
		assert_eq!(megabytes(status, "Missing:"), 0);
	}
}
