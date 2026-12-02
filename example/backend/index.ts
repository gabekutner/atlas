import {createAtlas} from "./atlas.ts";
import CONST from "./CONST.ts";
import {startServer} from "./server.ts";
import {createPlayer, readTrips} from "./trips.ts";

const key = process.env.ATLAS_KEY, watchSecret = process.env.ATLAS_WATCH_SECRET;
if (!key || !watchSecret) {
	console.error("set ATLAS_KEY and ATLAS_WATCH_SECRET to the same values atlas-server has");
	process.exit(2);
}

const address = process.env.ATLAS_ADDRESS ?? CONST.ATLAS_ADDRESS, port = Number(process.env.PORT ?? CONST.PORT);
const trips = readTrips();

startServer({trips, player: createPlayer(createAtlas(address, key)), watchSecret}, port);
console.log(`the backend is on port ${port} with ${trips.size} trips, reporting to atlas-server at ${address}`);
