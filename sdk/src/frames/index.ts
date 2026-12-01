import type {Tracked} from "@connection/messages.ts";
import type {Playback} from "@playback/index.ts";
import {addUpdate, createPlayback, drawFrame} from "@playback/index.ts";
import CONST from "@src/CONST.ts";
import type MarkerFrame from "@src/types/MarkerFrame.ts";
import type {Clock} from "./clock.ts";
import {addArrival, createClock, getServerTime} from "./clock.ts";

/** Asks for a callback on the next frame. The tests pass their own to step frames by hand */
type Schedule = (callback: () => void) => unknown;

type Frames = {
	/** Asks for the next frame */
	schedule: Schedule;

	/** The shortest time markers are drawn behind live, in seconds, or the default when not given */
	minimumDelaySeconds: number | undefined;

	/** One playback per watched device */
	playbacks: Map<string, Playback>;

	/** One clock per watched device, since each device's updates are stamped by the server */
	clocks: Map<string, Clock>;

	/** When each device's last update arrived, in milliseconds since 1970 */
	arrivals: Map<string, number>;

	/** Called after every frame */
	listeners: Set<() => void>;

	/** What the last frame drew, by device */
	drawn: ReadonlyMap<string, MarkerFrame>;

	/** Whether the frame loop is running */
	isRunning: boolean;

	/** When the loop last ran, in milliseconds since 1970, to tell when the app was frozen */
	ticked: number | undefined;
};

/**
 * Creates frames with nothing watched and no loop running
 */
function createFrames(schedule: Schedule = scheduleAnimationFrame): Frames {
	return {schedule, minimumDelaySeconds: undefined, playbacks: new Map(), clocks: new Map(), arrivals: new Map(), listeners: new Set(), drawn: new Map(), isRunning: false, ticked: undefined};
}

/**
 * Starts drawing a device from nothing, replacing any playback it had
 */
function startPlayback(frames: Frames, device: string): void {
	frames.playbacks.set(device, createPlayback(frames.minimumDelaySeconds));
	frames.clocks.set(device, createClock());
}

/**
 * Stops drawing a device, at once
 */
function removePlayback(frames: Frames, device: string): void {
	frames.playbacks.delete(device);
	frames.clocks.delete(device);
	frames.arrivals.delete(device);
	if (frames.drawn.has(device)) {
		frames.drawn = new Map([...frames.drawn].filter(isNotFor.bind(null, device)));
	}
}

/**
 * Passes an update to its device's playback. A device silent for too long
 * starts over rather than drive through what it missed
 */
function addTracked(frames: Frames, device: string, tracked: Tracked): void {
	const now = Date.now();
	resetIfFrozen(frames, now);
	if (frames.playbacks.has(device) && now - (frames.arrivals.get(device) ?? now) > CONST.FRAMES.SILENT_MS) {
		startPlayback(frames, device);
	}

	frames.arrivals.set(device, now);
	const playback = frames.playbacks.get(device), clock = frames.clocks.get(device), stamped = Date.parse(tracked.now.at);
	if (playback && clock && !Number.isNaN(stamped)) {
		addUpdate(playback, tracked, addArrival(clock, stamped, now));
	}
}

/**
 * Starts a forgotten device over, so it isn't drawn until it's heard from again
 */
function resetPlayback(frames: Frames, device: string): void {
	if (frames.playbacks.has(device)) {
		startPlayback(frames, device);
	}
}

/**
 * Draws every device at `now` and tells the listeners
 */
function drawFrames(frames: Frames, now: number): void {
	const drawn = new Map<string, MarkerFrame>();
	for (const [device, playback] of frames.playbacks) {
		const clock = frames.clocks.get(device);
		const frame = drawFrame(playback, clock ? getServerTime(clock, now) : now);
		if (frame) {
			drawn.set(device, {device, ...frame});
		}
	}

	frames.drawn = drawn;
	for (const listener of frames.listeners) {
		listener();
	}
}

/**
 * Gets what the last frame drew, by device
 */
function getFrames(frames: Frames): ReadonlyMap<string, MarkerFrame> {
	return frames.drawn;
}

/**
 * Calls `listener` after every frame, starting the loop if it isn't running,
 * and gets a function that stops listening
 */
function subscribeFrames(frames: Frames, listener: () => void): () => void {
	frames.listeners.add(listener);
	if (!frames.isRunning) {
		frames.isRunning = true;
		frames.ticked = Date.now();
		frames.schedule(drawNextFrame.bind(null, frames));
	}

	return removeListener.bind(null, frames, listener);
}

/**
 * Stops calling `listener`. The loop stops on its next frame once nobody is
 * listening
 */
function removeListener(frames: Frames, listener: () => void): void {
	frames.listeners.delete(listener);
}

/**
 * Starts every device over when the app was frozen for a while, rather than
 * drive through what it missed
 */
function resetIfFrozen(frames: Frames, now: number): void {
	if (frames.ticked === undefined) {
		return;
	}

	if (now - frames.ticked > CONST.FRAMES.FROZEN_MS) {
		for (const device of frames.playbacks.keys()) {
			startPlayback(frames, device);
		}
	}

	frames.ticked = now;
}

/**
 * Draws a frame and asks for the next one, or stops the loop once nobody is
 * listening
 */
function drawNextFrame(frames: Frames): void {
	if (frames.listeners.size === 0) {
		frames.isRunning = false;
		frames.ticked = undefined;
		return;
	}

	resetIfFrozen(frames, Date.now());
	drawFrames(frames, Date.now());
	frames.schedule(drawNextFrame.bind(null, frames));
}

/**
 * Asks the phone for the next animation frame
 */
function scheduleAnimationFrame(callback: () => void): void {
	requestAnimationFrame(callback);
}

/**
 * Whether a drawn entry belongs to any device but `device`
 */
function isNotFor(device: string, entry: [string, MarkerFrame]): boolean {
	return entry[0] !== device;
}

export type {Frames, Schedule};
export {addTracked, createFrames, drawFrames, getFrames, removePlayback, resetPlayback, startPlayback, subscribeFrames};
