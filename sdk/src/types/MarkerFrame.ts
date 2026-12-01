import type Point from "./Point.ts";

/** Where to draw a watched device on this frame */
type MarkerFrame = {
	/** The device's ID */
	device: string;

	/** Where to draw the device */
	position: Point;

	/** Which way the device faces, in degrees clockwise from north */
	heading: number;

	/** How fast the device is drawn moving, in meters per second */
	speed: number;

	/**
     * The rest of the device's route, starting at `position`.
     *
     * Empty when the marker frame isn't following one
     */
	route: Point[];
};

export default MarkerFrame;
