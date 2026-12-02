import type PlayingTrip from "@src/types/PlayingTrip";
import type TripSummary from "@src/types/TripSummary";

type Backend = {
	/** The device to watch, once the backend has answered */
	device: string | null;

	/** The trips the backend can play */
	trips: TripSummary[];

	/** The trip the device is on, if any */
	playingTrip: PlayingTrip | null;

	/** Callback fired to start playing a trip */
	setPlayingTrip: (id: string) => void;

	/** Callback fired to stop the trip that's playing */
	removePlayingTrip: () => void;
};

export default Backend;
