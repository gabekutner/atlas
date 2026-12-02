The `atlas-reader` crate reads what the `atlas-builder` crate writes. Point it at a tiles folder, or at a bucket the tiles were uploaded to, and it reads the manifest, then hands out road tiles by number, opening each one the first time it is asked for.

A tile is never copied into memory. Its file is mapped, so the operating system brings in only the parts that are read and lets them go when memory is short. Once nothing holds a tile and it has gone unused for the time given when the tiles were opened, it is let go altogether.

From a bucket, a tile is downloaded the first time it is needed and kept in a cache folder. The cache is held to a size limit by deleting the files unused for the longest, and a file that was deleted is downloaded again the next time it is needed.

Each tile gives access to its intersections, the road segments leaving them, each segment's shape, name and traffic controls, the segments near a point through its bins, and the turns that are banned. The grid works out which tile and bin a point falls in, and which tiles surround it.
