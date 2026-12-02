import type Trip from "./Trip";

type PlayingTrip = {
	/** The trip the device is on */
	trip: Trip;

	/** When the trip started on this phone's clock, in milliseconds since 1970 */
	startedAt: number;
};

export default PlayingTrip;
