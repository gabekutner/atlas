import {describe, expect, it, vi} from "vitest";
import type {Tracked} from "@connection/messages.ts";
import type {Frames} from "@frames/index.ts";
import {addTracked, createFrames, drawFrames, getFrames, resetPlayback, startPlayback, subscribeFrames} from "@frames/index.ts";
import {distance} from "@geometry/index.ts";
import type MarkerFrame from "@src/types/MarkerFrame.ts";
import type Point from "@src/types/Point.ts";

type Scheduled = {
	/** The frame waiting to run, if any */
	next: (() => void) | null;
};

const start = Date.parse("2026-11-21T12:00:00Z");

/**
 * Keeps the callback for the next frame instead of running it
 */
function setScheduled(scheduled: Scheduled, callback: () => void): void {
	scheduled.next = callback;
}

/**
 * Runs the kept frame, if there is one
 */
function runScheduledFrame(scheduled: Scheduled): void {
	const next = scheduled.next;
	scheduled.next = null;
	next?.();
}

/**
 * Creates frames that draw no minimum delay behind live, stepped by hand
 */
function createScheduledFrames(scheduled: Scheduled): Frames {
	const frames = createFrames(setScheduled.bind(null, scheduled));
	frames.minimumDelaySeconds = 0;

	return frames;
}

/**
 * Listens to frames without doing anything, so the loop keeps running
 */
function ignoreFrame(): void {}

/**
 * Gets an update placing a device standing still at time `at`
 */
function getStandingUpdate(at: number): Tracked {
	const point = {latitude: 40.76, longitude: -111.89}, when = new Date(at).toISOString();
	return {now: {at: when, point, speed: 0}, matched: {at: when, position: point, jump: true}};
}

/**
 * Gets the point `meters` east of the starting point
 */
function getPointEast(meters: number): Point {
	return {latitude: 40.76, longitude: -111.89 + meters / (111320 * Math.cos(40.76 * Math.PI / 180))};
}

/**
 * Gets the update from a device driving east at 12 meters per second, its clock
 * `off` milliseconds from the phone's
 */
function getDrivingUpdate(second: number, off: number): Tracked {
	const at = new Date(start + second * 1000 + off).toISOString(), path = second ? [getPointEast(12 * (second - 1))] : [];
	return {now: {at, point: getPointEast(12 * second), speed: 12}, matched: {at, position: getPointEast(12 * second), path, jump: second === 0, ahead: [getPointEast(12 * second + 40)]}};
}

/**
 * Gets how far a drawn frame is from a point, in meters
 */
function getMetersFrom(frame: MarkerFrame | undefined, point: Point): number {
	return distance(frame!.position, point);
}

/**
 * Gets the largest step the car takes between frames
 */
function getLargestStep(off: number): number | null {
	const frames = createScheduledFrames({next: null}), clock = vi.spyOn(Date, "now");
	let largest: number | null = null, last: Point | null = null, next = 0;
	startPlayback(frames, "car");
	for (let t = 0; t <= 60_000; t += 16) {
		clock.mockReturnValue(start + t);
		for (; next * 1000 <= t; next++) {
			addTracked(frames, "car", getDrivingUpdate(next, off));
		}

		drawFrames(frames, start + t);
		const drawn = getFrames(frames).get("car");
		const here = drawn ? drawn.position : null;
		if (here && last && t > 20_000) {
			largest = Math.max(largest ?? 0, distance(last, here));
		}

		last = here;
	}

	clock.mockRestore();
	return largest;
}

describe("the frames", () => {
	it("draws each watched device that's been seen, and only those", () => {
		const frames = createScheduledFrames({next: null});
		startPlayback(frames, "car");
		startPlayback(frames, "bike");

		addTracked(frames, "car", getStandingUpdate(Date.now()));
		addTracked(frames, "bus", getStandingUpdate(Date.now()));
		drawFrames(frames, Date.now() + 100);

		expect([...getFrames(frames).keys()]).toEqual(["car"]);
		expect(getFrames(frames).get("car")?.device).toBe("car");
	});

	it("stops drawing a device once it's forgotten", () => {
		const frames = createScheduledFrames({next: null});
		startPlayback(frames, "car");
		addTracked(frames, "car", getStandingUpdate(Date.now()));
		drawFrames(frames, Date.now() + 100);

		resetPlayback(frames, "car");
		drawFrames(frames, Date.now() + 200);

		expect(getFrames(frames).size).toBe(0);
	});

	it("draws smoothly however far the watching phone's clock is from the device's", () => {
		for (const off of [0, 3_000, 30_000, 120_000, -3_000, -30_000, -120_000]) {
			expect(getLargestStep(off), `with the clocks ${off} ms apart`).toBeLessThan(12 * 16 / 1000 * 1.5);
		}
	});

	it("starts the marker over after the app was frozen, so it never drives through the stretch it missed", () => {
		const scheduled: Scheduled = {next: null}, frames = createScheduledFrames(scheduled), clock = vi.spyOn(Date, "now");
		startPlayback(frames, "car");
		clock.mockReturnValue(start);
		subscribeFrames(frames, ignoreFrame);
		for (let second = 0; second <= 3; second++) {
			clock.mockReturnValue(start + second * 1000);
			addTracked(frames, "car", getDrivingUpdate(second, 0));
			runScheduledFrame(scheduled);
		}

		clock.mockReturnValue(start + 33_000);
		for (let second = 4; second <= 33; second++) {
			addTracked(frames, "car", getDrivingUpdate(second, 0));
		}

		runScheduledFrame(scheduled);
		const drawn = getFrames(frames).get("car");
		clock.mockRestore();

		expect(drawn).toBeDefined();
		expect(getMetersFrom(drawn, getPointEast(12 * 33))).toBeLessThan(15);
	});

	it("starts the marker over after a long silence, so it never drives through the stretch it missed", () => {
		const frames = createScheduledFrames({next: null}), clock = vi.spyOn(Date, "now");
		startPlayback(frames, "car");
		for (let second = 0; second <= 3; second++) {
			clock.mockReturnValue(start + second * 1000);
			addTracked(frames, "car", getDrivingUpdate(second, 0));
			drawFrames(frames, start + second * 1000);
		}

		clock.mockReturnValue(start + 20_000);
		addTracked(frames, "car", getDrivingUpdate(20, 0));
		drawFrames(frames, start + 20_000);
		const drawn = getFrames(frames).get("car");
		clock.mockRestore();

		expect(drawn).toBeDefined();
		expect(getMetersFrom(drawn, getPointEast(12 * 20))).toBeLessThan(15);
	});

	it("runs frames only while someone is looking", () => {
		const scheduled: Scheduled = {next: null}, frames = createScheduledFrames(scheduled);

		const stop = subscribeFrames(frames, ignoreFrame);
		const before = getFrames(frames);
		runScheduledFrame(scheduled);
		expect(getFrames(frames)).not.toBe(before);
		expect(scheduled.next).not.toBeNull();

		stop();
		runScheduledFrame(scheduled);
		expect(scheduled.next).toBeNull();
	});
});
