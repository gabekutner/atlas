import type Point from "@src/types/Point.ts";

type Along = Point & {
	/** How far along the road the spot is, in meters */
	d: number;
};

type Placed = Along & {
	/** When the device was matched here, in milliseconds since 1970 */
	t: number;
};

type Speed = {
	/** When the speed was reported, in milliseconds since 1970 */
	t: number;

	/** The reported speed, in meters per second */
	speed: number;

	/** The distance travelled up to this report, in meters */
	total: number;
};

type Anchor = {
	/** When the device was matched, in milliseconds since 1970 */
	t: number;

	/** How far the matched position was from the distance worked out from speeds, in meters */
	offset: number;
};

type Slide = {
	/** Where the device was drawn when the slide started */
	from: Point;

	/** When the slide started, in milliseconds since 1970 */
	started: number;
};

type Away = {
	/** Where the device rested off the road */
	position: Point;

	/** When the device left the road, in milliseconds since 1970 */
	from: number;

	/** When it came back to the road, or `Infinity` while it's still away */
	until: number;
};

type Late = {
	/** When the update arrived, in milliseconds since 1970 */
	t: number;

	/** How late it arrived, in seconds */
	late: number;
};

type Resting = {
	/** How far along the road the device would come to rest on its own, in meters */
	rest: number;

	/** How far along the road the stop it's pulled to is, in meters */
	stop: number;
};

type Bend = {
	/** Where to draw the device */
	position: Point;

	/** Which way the device faces there, or null where the road is too short to tell */
	heading: number | null;
};

type Shown = {
	/** How far along the road the device is drawn, in meters */
	d: number;

	/** How fast the device is drawn moving, in meters per second */
	speed: number;

	/** Where the device is drawn */
	position: Point;

	/** Which way the device faces, in degrees clockwise from north */
	heading: number;

	/** Whether `heading` has been set from the road yet */
	isHeaded: boolean;

	/** The slide the device is in the middle of, if any */
	slide: Slide | null;

	/** Whether the device is drawn resting off the road */
	isAway: boolean;
};

type Drawn = {
	/** Where to draw the device */
	position: Point;

	/** Which way the device faces, in degrees clockwise from north */
	heading: number;

	/** How fast the device is drawn moving, in meters per second */
	speed: number;

	/** The rest of the route, starting at `position`. Empty without a route */
	route: Point[];
};

type Playback = {
	/** The shortest delay, in seconds */
	least: number;

	/** The delay now, in seconds, once the first frame sets it */
	delay: number | null;

	/** Where the device is drawn, once the first frame draws it */
	shown: Shown | null;

	/** The road the device has driven */
	track: Placed[];

	/** The road the server expects next */
	ahead: Along[];

	/** The rest of the device's route, if it's following one */
	route: Along[];

	/** When and where the device went off the road, if it has */
	offRoad: Away | null;

	/** How far along the road is clear to drive at speed, in meters */
	clearEnd: number | null;

	/** The speed limit of the road, in meters per second */
	limit: number;

	/** Whether the device is following its route */
	isOnRoute: boolean;

	/** How far along the road each stop on the route is, in meters */
	stops: number[];

	/** Where the device must stop until the server sends more road, in meters along the road */
	holdAt: number | null;

	/** The speeds the device reported, oldest first */
	speeds: Speed[];

	/** How far matched positions were from the distance worked out from speeds, oldest first */
	anchors: Anchor[];

	/** When the last frame was drawn, in milliseconds since 1970 */
	lastFrame: number;

	/** How late recent updates arrived */
	lateness: Late[];

	/** When the last update arrived, in milliseconds since 1970 */
	lastArrival: number;

	/** Until this time, lateness isn't measured, while a backlog arrives after an outage */
	catchingUp: number;

	/** The time now, on the device's clock */
	now: number;
};

export type {Along, Anchor, Away, Bend, Drawn, Late, Placed, Playback, Resting, Shown, Slide, Speed};
