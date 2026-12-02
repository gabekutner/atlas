type MarkerProps = {
	/** The direction the device is heading, in degrees from north */
	heading: number;

	/** The map's current bearing, so the car faces the right way however the map is turned */
	bearing: number;

	/** The map's current pitch, so the car is drawn at the right tilt */
	pitch: number;
};

export default MarkerProps;
