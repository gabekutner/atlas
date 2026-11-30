use crate::read::Tags;

const KM_PER_MILE: f64 = 1.609344;
const KM_PER_KNOT: f64 = 1.852;

const ALLOWED: [&str; 5] = ["yes", "designated", "permissive", "destination", "customers"];
const FORBIDDEN: [&str; 6] = ["no", "private", "agricultural", "forestry", "delivery", "emergency"];
const CAR_ACCESS: [&str; 4] = ["access", "vehicle", "motor_vehicle", "motorcar"];
const CAR_ONLY: [&str; 2] = ["motor_vehicle", "motorcar"];
const FOOT_ACCESS: [&str; 2] = ["access", "foot"];

pub const CAR_FORWARD: u8 = 1;
pub const CAR_BACKWARD: u8 = 2;
const FOOT: u8 = 4;

pub const CAR: u8 = CAR_FORWARD | CAR_BACKWARD;
pub const ISLAND: u8 = 8;

const KINDS: [(&str, u8, bool, bool); 20] = [
	("motorway", 0, true, false),
	("motorway_link", 0, true, false),
	("trunk", 1, true, true),
	("trunk_link", 1, true, true),
	("primary", 2, true, true),
	("primary_link", 2, true, true),
	("secondary", 3, true, true),
	("secondary_link", 3, true, true),
	("tertiary", 4, true, true),
	("tertiary_link", 4, true, true),
	("unclassified", 5, true, true),
	("residential", 6, true, true),
	("living_street", 7, true, true),
	("service", 8, true, true),
	("pedestrian", 9, false, true),
	("footway", 10, false, true),
	("cycleway", 11, false, true),
	("path", 11, false, true),
	("track", 11, false, true),
	("steps", 12, false, true),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Road {
	pub class: u8,
	pub flags: u8,
	pub speed: u8,
}

impl Road {
	pub fn bytes(self) -> [u8; 4] {
		[self.class, self.flags, self.speed, 0]
	}
}

pub fn interpret(tags: &Tags) -> Option<Road> {
	let (class, car, foot) = kind(tags.get("highway"))?;

	if tags.get("area") == "yes" {
		return None;
	}

	let car =
		if car { permitted(tags, &CAR_ACCESS, true) } else { permitted(tags, &CAR_ONLY, false) };
	let foot = permitted(tags, &FOOT_ACCESS, foot);

	if !car && !foot {
		return None;
	}

	let (forward, backward) = directions(tags);
	let mut flags = 0;
	flags |= if car && forward { CAR_FORWARD } else { 0 };
	flags |= if car && backward { CAR_BACKWARD } else { 0 };
	flags |= if foot { FOOT } else { 0 };

	Some(Road { class, flags, speed: if car { speed(tags.get("maxspeed")) } else { 0 } })
}

fn kind(highway: &str) -> Option<(u8, bool, bool)> {
	let found = KINDS.iter().find(|(name, ..)| *name == highway)?;

	Some((found.1, found.2, found.3))
}

fn permitted(tags: &Tags, keys: &[&str], by_default: bool) -> bool {
	let mut result = by_default;

	for key in keys {
		let value = tags.get(key);

		if ALLOWED.contains(&value) {
			result = true;
		}

		if FORBIDDEN.contains(&value) {
			result = false;
		}
	}

	result
}

pub fn label(tags: &Tags) -> String {
	let name = tags.get("name").trim();
	if !name.is_empty() {
		return name.to_string();
	}

	let numbers = listed(tags.get("ref"));
	if !numbers.is_empty() || !tags.get("highway").ends_with("_link") {
		return numbers;
	}

	let leads = [listed(tags.get("destination:ref")), listed(tags.get("destination"))];
	match leads.into_iter().find(|lead| !lead.is_empty()) {
		Some(lead) => format!("ramp to {lead}"),
		None => String::new(),
	}
}

fn listed(value: &str) -> String {
	let parts: Vec<&str> =
		value.split(';').map(str::trim).filter(|part| !part.is_empty()).collect();

	parts.join(" / ")
}

fn directions(tags: &Tags) -> (bool, bool) {
	let highway = tags.get("highway");
	let junction = tags.get("junction");

	match tags.get("oneway") {
		"-1" | "reverse" => (false, true),
		"yes" | "true" | "1" => (true, false),
		"no" | "false" | "0" => (true, true),
		_ if junction == "roundabout" || junction == "circular" => (true, false),
		_ if highway == "motorway" || highway == "motorway_link" => (true, false),
		_ => (true, true),
	}
}

fn speed(value: &str) -> u8 {
	let value = value.trim().to_lowercase();
	let end = value.find(not_numeric).unwrap_or(value.len());

	let Ok(number) = value[..end].parse::<f64>() else {
		return 0;
	};

	let km = match value[end..].trim() {
		"mph" => number * KM_PER_MILE,
		"knots" => number * KM_PER_KNOT,
		"" | "km/h" | "kmh" | "kph" => number,
		_ => return 0,
	};

	if km <= 0.0 {
		return 0;
	}

	km.round().min(255.0) as u8
}

fn not_numeric(c: char) -> bool {
	!c.is_ascii_digit() && c != '.'
}

#[cfg(test)]
mod tests {
	use super::*;

	fn road(pairs: &[(&'static str, &'static str)]) -> Option<Road> {
		interpret(&Tags::new(pairs.to_vec()))
	}

	#[test]
	fn a_residential_street_is_open_to_everyone_both_ways() {
		let want = Road { class: 6, flags: CAR_FORWARD | CAR_BACKWARD | FOOT, speed: 0 };
		assert_eq!(road(&[("highway", "residential")]), Some(want));
	}

	#[test]
	fn things_that_are_not_roads_are_dropped() {
		assert_eq!(road(&[("building", "yes")]), None);
		assert_eq!(road(&[("highway", "construction")]), None);
		assert_eq!(road(&[("highway", "pedestrian"), ("area", "yes")]), None);
		assert_eq!(road(&[("highway", "service"), ("access", "private")]), None);
	}

	#[test]
	fn a_footway_is_for_walking_only() {
		let want = Road { class: 10, flags: FOOT, speed: 0 };
		assert_eq!(road(&[("highway", "footway"), ("maxspeed", "30")]), Some(want));
	}

	#[test]
	fn one_way_applies_to_cars_and_not_to_walking() {
		let forward = road(&[("highway", "residential"), ("oneway", "yes")]).unwrap();
		let backward = road(&[("highway", "residential"), ("oneway", "-1")]).unwrap();
		let motorway = road(&[("highway", "motorway")]).unwrap();
		let roundabout = road(&[("highway", "primary"), ("junction", "roundabout")]).unwrap();

		assert_eq!(forward.flags, CAR_FORWARD | FOOT);
		assert_eq!(backward.flags, CAR_BACKWARD | FOOT);
		assert_eq!(motorway.flags, CAR_FORWARD);
		assert_eq!(roundabout.flags, CAR_FORWARD | FOOT);
	}

	#[test]
	fn access_tags_override_the_defaults() {
		let no_cars = road(&[("highway", "residential"), ("motor_vehicle", "no")]).unwrap();
		let no_walking = road(&[("highway", "primary"), ("foot", "no")]).unwrap();

		assert_eq!(no_cars.flags, FOOT);
		assert_eq!(no_walking.flags, CAR_FORWARD | CAR_BACKWARD);
	}

	#[test]
	fn general_access_tags_do_not_open_a_footway_to_cars() {
		let open = road(&[("highway", "footway"), ("access", "yes")]).unwrap();
		let vehicles = road(&[("highway", "path"), ("vehicle", "yes")]).unwrap();
		let cars = road(&[("highway", "track"), ("motor_vehicle", "yes")]).unwrap();

		assert_eq!(open.flags, FOOT);
		assert_eq!(vehicles.flags, FOOT);
		assert_eq!(cars.flags, CAR | FOOT);
	}

	#[test]
	fn a_road_without_a_name_goes_by_its_route_number() {
		let named = Tags::new(vec![("name", "Eastshore Freeway"), ("ref", "I 80")]);
		let numbered = Tags::new(vec![("ref", "I 80;US 6")]);

		let ramp = Tags::new(vec![("highway", "motorway_link"), ("destination:ref", "I 280")]);
		let exit =
			Tags::new(vec![("highway", "motorway_link"), ("destination", "San Jose;Daly City")]);

		assert_eq!(label(&named), "Eastshore Freeway");
		assert_eq!(label(&numbered), "I 80 / US 6");
		assert_eq!(label(&Tags::new(vec![("highway", "service")])), "");
		assert_eq!(label(&ramp), "ramp to I 280");
		assert_eq!(label(&exit), "ramp to San Jose / Daly City");
	}

	#[test]
	fn speed_limits_are_stored_in_km_per_hour() {
		assert_eq!(speed("50"), 50);
		assert_eq!(speed("25 mph"), 40);
		assert_eq!(speed("30mph"), 48);
		assert_eq!(speed("60 km/h"), 60);
		assert_eq!(speed(""), 0);
		assert_eq!(speed("walk"), 0);
		assert_eq!(speed("none"), 0);
	}
}
