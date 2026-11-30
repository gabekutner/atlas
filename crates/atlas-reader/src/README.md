The `atlas-reader` crate reads what the `atlas-builder` crate writes. Point it at a tiles folder and it reads the manifest, then hands out road tiles by number, loading each one from disk the first time it is asked for.

A tile is kept in memory while anything holds it. Once nothing does and it has gone unused for the time given to `Tiles::open`, it is let go, so a long-running process only keeps the parts of the map it is using.

Each tile gives access to its intersections, the road segments leaving them, each segment's shape, name and traffic controls, the segments near a point through its bins, and the turns that are banned. The grid works out which tile and bin a point falls in, and which tiles surround it.
