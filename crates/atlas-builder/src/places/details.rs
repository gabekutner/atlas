use crate::read::Tags;

const LOCALITY_KINDS: &str = "country state province region county city town village suburb";
const KINDS: &str = "amenity shop tourism leisure office craft healthcare historic place building";

#[derive(Clone, Debug, PartialEq)]
pub struct Details {
	pub notable: bool,
	pub locality: bool,
	pub population: u32,
	pub name: String,
	pub kind: String,
	pub number: String,
	pub street: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
	pub latitude: i32,
	pub longitude: i32,
	pub details: Details,
}

impl Details {
	pub fn new(name: &str, kind: &str, number: &str, street: &str) -> Details {
		let (name, kind) = (name.to_string(), kind.to_string());
		let (number, street) = (number.to_string(), street.to_string());

		Details { notable: false, locality: false, population: 0, name, kind, number, street }
	}

	pub fn at(self, latitude: i32, longitude: i32) -> Place {
		Place { latitude, longitude, details: self }
	}
}

pub fn read(tags: &Tags) -> Option<Details> {
	let name = tags.get("name").trim();
	let number = tags.get("addr:housenumber").trim();
	let street = tags.get("addr:street").trim();
	let kind = KINDS.split(' ').map(|key| tags.get(key)).find(|value| !matches!(*value, "" | "no"));
	let addressed = !number.is_empty() && !street.is_empty();

	let kind = match (kind, name.is_empty(), addressed) {
		(Some("yes"), false, _) => "building",
		(Some(kind), false, _) => kind,
		(_, _, true) => "address",
		_ => return None,
	};

	let notable = !tags.get("wikidata").is_empty() || !tags.get("wikipedia").is_empty();
	let place = tags.get("place");
	let locality = !name.is_empty() && LOCALITY_KINDS.split(' ').any(|kind| kind == place);
	let population = if locality { population(tags.get("population")) } else { 0 };

	Some(Details { notable, locality, population, ..Details::new(name, kind, number, street) })
}

fn population(tagged: &str) -> u32 {
	let written = tagged.trim().chars().take_while(|c| c.is_ascii_digit() || ",. '".contains(*c));
	let digits = written.filter_map(|c| c.to_digit(10));

	digits.fold(0, |n: u32, d| n.saturating_mul(10).saturating_add(d))
}

#[cfg(test)]
mod tests {
	use super::*;

	const NUMBER: &str = "addr:housenumber";
	const STREET: &str = "addr:street";

	fn details(pairs: &[(&'static str, &'static str)]) -> Option<Details> {
		read(&Tags::new(pairs.to_vec()))
	}

	#[test]
	fn a_named_shop_is_a_place_of_its_kind() {
		let shop = [("amenity", "cafe"), ("name", "Blue Bottle Coffee")];
		let cafe = details(&[shop[0], shop[1], (NUMBER, "1"), (STREET, "Ferry Building")]);

		assert_eq!(cafe, Some(Details::new("Blue Bottle Coffee", "cafe", "1", "Ferry Building")));
	}

	#[test]
	fn a_named_building_is_a_building() {
		let building = details(&[("building", "yes"), ("name", "Ferry Building")]);

		assert_eq!(building, Some(Details::new("Ferry Building", "building", "", "")));
	}

	#[test]
	fn a_house_number_on_a_street_is_an_address() {
		let house = details(&[("building", "house"), (NUMBER, "742"), (STREET, "Evergreen")]);

		assert_eq!(house, Some(Details::new("", "address", "742", "Evergreen")));
	}

	#[test]
	fn nameless_or_streetless_things_are_not_places() {
		assert_eq!(details(&[("shop", "bakery")]), None);
		assert_eq!(details(&[(NUMBER, "12")]), None);
		assert_eq!(details(&[("highway", "residential"), ("name", "Elm Street")]), None);
		assert_eq!(details(&[("amenity", "no"), ("name", "Nothing")]), None);
	}

	#[test]
	fn a_place_with_a_wikipedia_entry_is_notable() {
		let park = details(&[("leisure", "park"), ("name", "Dolores Park"), ("wikidata", "Q1")]);
		let church = details(&[("amenity", "church"), ("name", "Dolores Park Church")]);

		assert_eq!(park.map(|d| d.notable), Some(true));
		assert_eq!(church.map(|d| d.notable), Some(false));
	}

	#[test]
	fn a_city_town_or_country_is_a_locality() {
		let city = details(&[("place", "city"), ("name", "Paris")]);
		let hamlet = details(&[("place", "hamlet"), ("name", "Nowhere")]);
		let cafe = details(&[("amenity", "cafe"), ("name", "Café de Paris")]);

		assert_eq!(city.map(|d| d.locality), Some(true));
		assert_eq!(hamlet.map(|d| d.locality), Some(false));
		assert_eq!(cafe.map(|d| d.locality), Some(false));
	}

	#[test]
	fn a_locality_keeps_its_population_however_it_is_written() {
		let (city, town) = (("place", "city"), ("place", "town"));
		let city = details(&[city, ("name", "New York"), ("population", "8,336,817")]);
		let town = details(&[town, ("name", "Bourg"), ("population", "12.345 (2020)")]);
		let cafe = details(&[("amenity", "cafe"), ("name", "Big Cafe"), ("population", "500")]);

		assert_eq!(city.map(|d| d.population), Some(8_336_817));
		assert_eq!(town.map(|d| d.population), Some(12_345));
		assert_eq!(cafe.map(|d| d.population), Some(0));
		assert_eq!(population("lots"), 0);
	}
}
