type MarkerLayerProps = {
	/** The device whose marker is drawn */
	device: string;

	/** The map's current bearing, so the marker faces the right way however the map is turned */
	bearing: number;

	/** The map's current pitch, so the marker is drawn at the right tilt */
	pitch: number;
};

export default MarkerLayerProps;
