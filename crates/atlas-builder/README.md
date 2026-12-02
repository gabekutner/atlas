The `atlas-builder` crate turns an OpenStreetMap extract into the files the rest of this repository reads from. It reads the extract once per step instead of loading it all at once, so it can build anything from a city to the planet on a machine with enough disk space.

It writes road files, cut into squares of the map, for looking up roads. When asked to with `--include`, it also writes:

* a `cells` folder, the map cut into cells with the time it takes to cross each one, so long routes don't have to search every road
* a `places` folder for searching by name

### Running it

Download a `.pbf` extract of the area you want, from [Geofabrik](https://download.geofabrik.de/) for a country or state, [BBBike](https://download.bbbike.org/osm/bbbike/) for a city, or [OpenStreetMap](https://planet.openstreetmap.org/) for the planet. Then, from the root of the repository:

```bash
cargo run --release -p atlas-builder -- <path/to/extract.osm.pbf> <path/to/output-directory>
```

Git ignores the `data/` folder at the root of the repository, so it's a good place for both the extract and the output:

```bash
cargo run --release -p atlas-builder -- data/SanFrancisco.osm.pbf data/SanFrancisco
```

To build the `cells` or `places` folder as well, add `--include` for each one:

```bash
cargo run --release -p atlas-builder -- data/SanFrancisco.osm.pbf data/SanFrancisco --include=cells --include=places
```

The output folder holds the road files, with `cells/` and `places/` inside it when they were included. Each folder has a `manifest` listing its files and the build they came from.
