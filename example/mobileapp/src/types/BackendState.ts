type BackendState = {
	/** The device the backend reports for, which is the one to watch */
	device: string;

	/** The ID of the trip the device is on, if any */
	trip: string | null;

	/** How long the device has been on the trip, in milliseconds */
	elapsedMs: number | null;
};

export default BackendState;
