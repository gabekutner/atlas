import type TripSummary from "@src/types/TripSummary";

type TripsPageProps = {
	/** Whether the page is open */
	isVisible: boolean;

	/** The trips the backend can play */
	trips: TripSummary[];

	/** The ID of the trip that's playing, if any */
	playingTripID: string | null;

	/** Callback fired to go back to the page before */
	onBack: () => void;

	/** Callback fired when a trip is picked to play */
	onTripPress: (id: string) => void;

	/** Callback fired to stop the trip that's playing */
	onStopPress: () => void;
};

export default TripsPageProps;
