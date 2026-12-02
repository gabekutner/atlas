import type {Point} from "@gabekutner/react-native-atlas";

type TimedPoint = Point & {
	/** How long after the trip starts the car is at this point, in milliseconds */
	offsetMs: number;
};

type Trip = {
	/** The trip's ID */
	id: string;

	/** The trip's name, such as "San Francisco: Twin Peaks" */
	name: string;

	/** What the phone in the car reports, in order */
	reports: TimedPoint[];

	/** Where the car really is, in order */
	truth: TimedPoint[];
};

export type {TimedPoint};
export default Trip;
