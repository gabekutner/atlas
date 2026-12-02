type TripSummary = {
	/** The trip's ID */
	id: string;

	/** The trip's name, such as "San Francisco: Twin Peaks" */
	name: string;

	/** How long the trip takes, in seconds */
	seconds: number;
};

export default TripSummary;
