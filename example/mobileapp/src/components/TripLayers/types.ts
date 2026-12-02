import type PlayingTrip from "@src/types/PlayingTrip";

type TripLayersProps = {
	/** The trip the device is on */
	playingTrip: PlayingTrip;

	/** Whether to draw a dot at each report the phone has sent */
	isReportsVisible: boolean;

	/** Whether to draw a circle where the car really is */
	isRealLocationVisible: boolean;

	/** Whether to draw a line along where the car has really been */
	isRealPathVisible: boolean;
};

export default TripLayersProps;
