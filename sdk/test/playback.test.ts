import {describe, expect, it} from "vitest";
import type {Tracked} from "@connection/messages.ts";
import {distance} from "@geometry/index.ts";
import type {Drawn, Playback} from "@playback/index.ts";
import {addUpdate, createPlayback, drawFrame} from "@playback/index.ts";
import type Point from "@src/types/Point.ts";

type Drive = {
	/** How fast the device drives east, in meters per second */
	speed: number;

	/** How far ahead the road is clear, in meters */
	clear: number;

	/** How far east the device's route ends, in meters, when it's following one */
	to?: number;
};

const origin = {latitude: 40.76, longitude: -111.89};
const frameMs = 16;
const start = Date.parse("2026-11-21T12:00:00Z");

/**
 * Gets the point `meters` east of the starting point
 */
function getPointEast(meters: number): Point {
	return {latitude: origin.latitude, longitude: origin.longitude + meters / (111320 * Math.cos(origin.latitude * Math.PI / 180))};
}

/**
 * Gets how far east of the starting point a point is, in meters
 */
function getMetersEast(p: Point): number {
	return (p.longitude - origin.longitude) * 111320 * Math.cos(origin.latitude * Math.PI / 180);
}

/**
 * Gets the time `n` seconds after the drive starts
 */
function getTime(n: number): number {
	return start + n * 1000;
}

/**
 * Gets the update the device sends at a second
 */
function getDriveUpdate(drive: Drive, second: number, jump = second === 0): Tracked {
	const here = getPointEast(drive.speed * second), before = getPointEast(drive.speed * Math.max(second - 1, 0));
	const progress = drive.to === undefined ? undefined : {polyline: encodePolyline([here, getPointEast(drive.to)])};
	const matched = {at: new Date(getTime(second)).toISOString(), position: here, path: jump ? [] : [before], jump, ahead: [getPointEast(drive.speed * second + Math.max(drive.clear, 30))], clear: drive.clear, progress};
	return {now: {at: matched.at, point: here, speed: drive.speed}, matched};
}

/**
 * Adds the drive's updates from second `from` to second `to`
 */
function feedUpdates(drive: Drive, playback: Playback, from: number, to: number): void {
	for (let second = from; second <= to; second++) {
		addUpdate(playback, getDriveUpdate(drive, second), getTime(second));
	}
}

/**
 * Draws every frame from `from` to `to` seconds, feeding the drive's updates as
 * they come due until `reportsUntil`
 */
function playFrames(playback: Playback, from: number, to: number, drive?: Drive, reportsUntil = to): Drawn[] {
	const drawn: Drawn[] = [];
	let next = Math.ceil(from);
	for (let now = getTime(from); now <= getTime(to); now += frameMs) {
		for (; drive && next <= reportsUntil && getTime(next) <= now; next++) {
			feedUpdates(drive, playback, next, next);
		}

		const frame = drawFrame(playback, now);
		if (frame) {
			drawn.push(frame);
		}
	}

	return drawn;
}

/**
 * Gets the largest step the car takes between frames
 */
function getLargestStep(drawn: Drawn[]): number {
	let largest = 0;
	for (let i = 1; i < drawn.length; i++) {
		largest = Math.max(largest, distance(drawn[i - 1].position, drawn[i].position));
	}

	return largest;
}

/**
 * Encodes one number in Google's polyline format
 */
function encodeNumber(value: number): string {
	let rest = value < 0 ? ~(value << 1) : value << 1, out = "";
	while (rest >= 0x20) {
		out += String.fromCharCode((0x20 | (rest & 0x1f)) + 63);
		rest >>= 5;
	}

	return out + String.fromCharCode(rest + 63);
}

/**
 * Encodes points in Google's polyline format
 */
function encodePolyline(points: Point[]): string {
	let latitude = 0, longitude = 0, out = "";
	for (const p of points) {
		const nextLatitude = Math.round(p.latitude * 1e5), nextLongitude = Math.round(p.longitude * 1e5);
		out += encodeNumber(nextLatitude - latitude) + encodeNumber(nextLongitude - longitude);
		latitude = nextLatitude;
		longitude = nextLongitude;
	}

	return out;
}

/**
 * Whether a frame has a route
 */
function hasRoute(frame: Drawn): boolean {
	return frame.route.length > 0;
}

/**
 * Whether a frame has no route
 */
function hasNoRoute(frame: Drawn): boolean {
	return frame.route.length === 0;
}

describe("the playback", () => {
	it("draws nothing until the device has been seen for as long as it's drawn behind", () => {
		const playback = createPlayback(4);
		addUpdate(playback, getDriveUpdate({speed: 10, clear: 0}, 0), getTime(0));

		expect(drawFrame(playback, getTime(3))).toBeNull();
		expect(drawFrame(playback, getTime(4.1))).not.toBeNull();
	});

	it("moves smoothly along the road, a few seconds behind the device", () => {
		const drawn = playFrames(createPlayback(4), 0, 30, {speed: 10, clear: 0});
		const last = drawn[drawn.length - 1];

		expect(getLargestStep(drawn)).toBeLessThan(10 * frameMs / 1000 * 2);
		expect(getMetersEast(last.position)).toBeGreaterThan(10 * (30 - 4) - 15);
		expect(getMetersEast(last.position)).toBeLessThan(10 * (30 - 4) + 15);
		expect(last.heading).toBeCloseTo(90, 0);
	});

	it("never goes back along the road", () => {
		const drawn = playFrames(createPlayback(4), 0, 30, {speed: 10, clear: 0});

		for (let i = 1; i < drawn.length; i++) {
			expect(getMetersEast(drawn[i].position)).toBeGreaterThanOrEqual(getMetersEast(drawn[i - 1].position) - 0.01);
		}
	});

	it("carries on at speed through a gap in reports when the road ahead is clear", () => {
		const drawn = playFrames(createPlayback(4), 0, 30, {speed: 10, clear: 3000}, 20);
		const last = drawn[drawn.length - 1];

		expect(last.speed).toBeGreaterThan(8);
		expect(getMetersEast(last.position)).toBeGreaterThan(10 * (30 - 4) - 30);
	});

	it("comes to a stop through a gap in reports when it can't tell what's ahead", () => {
		const drawn = playFrames(createPlayback(4), 0, 40, {speed: 10, clear: 0}, 20);
		const last = drawn[drawn.length - 1];

		expect(last.speed).toBeLessThan(0.1);
		expect(getMetersEast(last.position)).toBeLessThan(10 * 20 + 30 + 1);
	});

	it("slides to where a device rests off the road, and stays there", () => {
		const playback = createPlayback(4), spot = {latitude: origin.latitude + 0.0002, longitude: getPointEast(100).longitude};
		feedUpdates({speed: 10, clear: 0}, playback, 0, 10);
		playFrames(playback, 10, 12);

		addUpdate(playback, {now: {at: new Date(getTime(12)).toISOString(), point: spot, speed: 0}, offRoad: spot}, getTime(12));
		const drawn = playFrames(playback, 12, 20);
		const last = drawn[drawn.length - 1];

		expect(last.speed).toBe(0);
		expect(distance(last.position, spot)).toBeLessThan(0.5);
	});

	it("slides rather than jumps when the device turns up somewhere new", () => {
		const playback = createPlayback(4), drive = {speed: 10, clear: 0};
		const drawn = playFrames(playback, 0, 15, drive);

		const moved = getDriveUpdate(drive, 15, true);
		moved.matched!.position = getPointEast(1000);
		addUpdate(playback, moved, getTime(15));
		const after = playFrames(playback, 15, 16);

		expect(getLargestStep([drawn[drawn.length - 1], ...after])).toBeLessThan(1000 / (500 / frameMs) * 3);
	});

	it("draws further behind when updates keep arriving late", () => {
		const playback = createPlayback(2), drive = {speed: 10, clear: 0};
		for (let second = 0; second <= 120; second++) {
			addUpdate(playback, getDriveUpdate(drive, Math.max(second - 6, 0)), getTime(second));
			playFrames(playback, second, second + 0.99);
		}

		expect(playback.delay).toBeGreaterThan(5);
	});
});

describe("a playback on a trip", () => {
	it("draws the route from the car to the destination", () => {
		const drawn = playFrames(createPlayback(2), 0, 12, {speed: 10, clear: 30, to: 500});
		const last = drawn[drawn.length - 1], route = last.route.map(getMetersEast);

		expect(last.route[0]).toEqual(last.position);
		expect(route[route.length - 1]).toBeCloseTo(500, 0);
		for (let i = 1; i < route.length; i++) {
			expect(route[i]).toBeGreaterThan(route[i - 1]);
		}
	});

	it("trims the route behind the car as it drives", () => {
		const drawn = playFrames(createPlayback(2), 0, 12, {speed: 10, clear: 30, to: 500}).filter(hasRoute);
		const early = drawn[Math.floor(drawn.length / 4)], late = drawn[drawn.length - 1];

		expect(getMetersEast(late.route[0])).toBeGreaterThan(getMetersEast(early.route[0]) + 20);
		expect(late.route.length).toBeLessThanOrEqual(early.route.length);
	});

	it("draws no route without a trip", () => {
		const drawn = playFrames(createPlayback(2), 0, 12, {speed: 10, clear: 30});

		expect(drawn.every(hasNoRoute)).toBe(true);
	});

	it("drops the route when the trip ends", () => {
		const playback = createPlayback(2);
		playFrames(playback, 0, 8, {speed: 10, clear: 30, to: 500});
		const drawn = playFrames(playback, 8, 14, {speed: 10, clear: 30});

		expect(hasNoRoute(drawn[drawn.length - 1])).toBe(true);
	});
});
