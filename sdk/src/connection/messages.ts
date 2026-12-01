import type Point from "@src/types/Point.ts";

type Estimate = {
	/** When the device was at this estimate, as an ISO 8601 timestamp */
	at: string;

	/** Where the device's own smoothed GPS is */
	point: Point;

	/** How fast the device is moving, in meters per second */
	speed?: number;

	/**
     * Which way the device is moving, in degrees clockwise from north.
     *
     * Missing when the device is moving too slow to tell
     */
	heading?: number;

	/** How far off the `point` attribute might be, in meters */
	uncertainty?: number;
};

type Road = {
	/** The road's name, such as "Market Street" */
	name?: string;

	/** The kind of road, such as "residential" or "motorway" */
	class?: string;

	/** The road's speed limit, in meters per second */
	speedLimit?: number;
};

type Progress = {
	/** How long the rest of the route should take, as a protobuf duration such as "312.5s" */
	remaining?: string;

	/** How far the rest of the route is, in meters */
	distance?: number;

	/** Whether the device has reached the end of the route */
	arrived?: boolean;

	/** Whether the device left the route and was given a new one */
	rerouted?: boolean;

	/** The rest of the route, as an encoded polyline */
	polyline?: string;
};

type Matched = {
	/** When the device was at `position`, as an ISO 8601 timestamp */
	at: string;

	/** Where the device was matched on the road */
	position: Point;

	/** The road the device was on */
	road?: Road;

	/** Which way the road runs where the device is, in degrees clockwise from north */
	heading?: number;

	/** The road driven since the last match, ending just before `position` */
	path?: Point[];

	/** Whether the device turned up somewhere it couldn't have driven to, so the road behind it starts over */
	jump?: boolean;

	/** The road the device is expected to take next, up to the first fork or 3 km */
	ahead?: Point[];

	/** How far ahead the road is clear to keep driving at speed, in meters */
	clear?: number;

	/** Whether the device is following its route */
	onRoute?: boolean;

	/** The route's stops ahead of the device */
	stops?: Point[];

	/** How far along its route the device is, when it's following one */
	progress?: Progress;
};

type Tracked = {
	/** Where the device itself says it is */
	now: Estimate;

	/** Where the device was matched on the road, once it's settled on one */
	matched?: Matched;

	/** Where the device is resting off the road, such as in a parking lot */
	offRoad?: Point;
};

type Message = {
	/** What the message is, which is "authorize", "authorized", "subscribe", "unsubscribe", "update", "forgotten", "error" or "heartbeat" */
	type: string;

	/** The token, in an "authorize" message */
	token?: string;

	/** The devices to subscribe to or unsubscribe from, or the devices an "error" refused */
	devices?: string[];

	/** The device an "update" or "forgotten" message is about */
	device?: string;

	/** The update itself, in an "update" message */
	tracked?: Tracked;

	/** Why the server refused, in an "error" message */
	reason?: string;

	/** When the token runs out, as an ISO 8601 timestamp, in an "authorized" message */
	expires?: string;
};

export type {Estimate, Matched, Message, Progress, Road, Tracked};
