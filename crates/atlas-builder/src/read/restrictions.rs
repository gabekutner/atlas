use std::collections::HashSet;

use crate::read::Tags;

pub struct Restriction {
	pub from: i64,
	pub via: i64,
	pub to: i64,
	pub only: bool,
}

#[derive(Default)]
pub struct Restrictions {
	list: Vec<Restriction>,
	vias: HashSet<i64>,
}

impl Restrictions {
	pub fn add(&mut self, restriction: Restriction) {
		self.vias.insert(restriction.via);
		self.list.push(restriction);
	}

	pub fn all(&self) -> &[Restriction] {
		&self.list
	}

	pub fn is_via(&self, point: i64) -> bool {
		self.vias.contains(&point)
	}
}

pub fn only(tags: &Tags) -> Option<bool> {
	if tags.get("type") != "restriction" || tags.get("except").split(';').any(|v| v == "motorcar") {
		return None;
	}

	let value = match tags.get("restriction:motorcar") {
		"" => tags.get("restriction"),
		for_cars => for_cars,
	};

	if value.starts_with("only_") {
		Some(true)
	} else if value.starts_with("no_") {
		Some(false)
	} else {
		None
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_restriction_says_what_is_banned_or_the_only_way_on() {
		let no_left = Tags::new(vec![("type", "restriction"), ("restriction", "no_left_turn")]);
		let only_straight =
			Tags::new(vec![("type", "restriction"), ("restriction", "only_straight_on")]);
		let for_cars =
			Tags::new(vec![("type", "restriction"), ("restriction:motorcar", "no_u_turn")]);

		assert_eq!(only(&no_left), Some(false));
		assert_eq!(only(&only_straight), Some(true));
		assert_eq!(only(&for_cars), Some(false));
	}

	#[test]
	fn restrictions_that_do_not_bind_cars_are_dropped() {
		let excepted = vec![
			("type", "restriction"),
			("restriction", "no_left_turn"),
			("except", "bus;motorcar"),
		];
		let a_route = Tags::new(vec![("type", "route"), ("restriction", "no_left_turn")]);
		let for_trucks =
			Tags::new(vec![("type", "restriction"), ("restriction:hgv", "no_left_turn")]);

		assert_eq!(only(&Tags::new(excepted)), None);
		assert_eq!(only(&a_route), None);
		assert_eq!(only(&for_trucks), None);
	}

	#[test]
	fn remembers_which_points_have_a_restriction() {
		let mut restrictions = Restrictions::default();
		restrictions.add(Restriction { from: 1, via: 99, to: 2, only: false });

		assert!(restrictions.is_via(99) && !restrictions.is_via(50));
		assert_eq!(restrictions.all().len(), 1);
	}
}
