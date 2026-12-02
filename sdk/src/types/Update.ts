import type {Tracked} from "@src/connection/messages.ts";

type Update = {
	/** The device's ID */
	device: string;

	/** Where the device says it is and where it was matched on the road */
	tracked: Tracked;
};

export default Update;
