import {lerp, turnTowards} from "@geometry/index.ts";
import CONST from "@src/CONST.ts";
import type Point from "@src/types/Point.ts";
import {getPlaybackTime} from "./delay.ts";
import {getCoastEnd, getOffsetAt, getReportedSpeed, getTravelled} from "./speed.ts";
import {getDrawnAt, getKnownEnd} from "./track.ts";
import type {Playback, Resting, Shown, Slide} from "./types.ts";

/**
 * Moves the drawn device on by `dt` seconds, easing towards where the device was at
 * the time being drawn
 */
function drawDevice(playback: Playback, now: number, dt: number): Shown {
	const t = getPlaybackTime(playback, now);
	const target = getDistanceAt(playback, t), targetSpeed = (getDistanceAt(playback, t + 250) - getDistanceAt(playback, t - 250)) * 2;
	if (!playback.shown) {
		const drawn = getDrawnAt(playback, target);
		playback.shown = {d: target, speed: targetSpeed, position: drawn.position, heading: drawn.heading ?? 0, isHeaded: drawn.heading != null, slide: null, isAway: false};
		return playback.shown;
	}

	const shown = playback.shown, end = getStopLine(playback);
	if (isOffRoad(playback, t)) {
		return drawRestingOffRoad(playback, shown, now);
	}

	if (shown.isAway) {
		shown.isAway = false;
		shown.slide = {from: shown.position, started: now};
		shown.d = target;
		shown.speed = 0;
	}

	if (target - shown.d > CONST.PLAYBACK.SLIDE_AFTER_METERS && !shown.slide) {
		shown.slide = {from: shown.position, started: now};
		shown.d = target;
		shown.speed = targetSpeed;
	}

	const floor = shown.d > target ? Math.min(getReportedSpeed(playback, t), getReportedSpeed(playback, t + CONST.PLAYBACK.CRAWL_LOOK_SECONDS * 1000)) * CONST.PLAYBACK.CRAWL_PACE : 0;
	const wanted = Math.max(targetSpeed * Math.max(1 - (shown.d - target) / CONST.PLAYBACK.EASE_BACK_METERS, 0), floor);
	const pull = Math.max(target - shown.d, 0) / CONST.PLAYBACK.SETTLE_SECONDS ** 2 + 2 * (Math.max(Math.min(wanted, targetSpeed), floor) - shown.speed) / CONST.PLAYBACK.SETTLE_SECONDS;
	const change = Math.min(Math.max(pull, -CONST.PLAYBACK.BRAKING), CONST.PLAYBACK.ACCELERATION) * dt;
	const room = Math.sqrt(2 * CONST.PLAYBACK.BRAKING * Math.max(end - shown.d, 0)), overshoot = Math.max(targetSpeed + Math.sqrt(2 * CONST.PLAYBACK.BRAKING * Math.max(target - shown.d, 0)), floor);
	shown.speed = Math.max(Math.min(shown.speed + change, room, overshoot), shown.speed - CONST.PLAYBACK.BRAKING * dt, 0);
	shown.d = shown.d <= end ? Math.min(shown.d + shown.speed * dt, end) : shown.d + shown.speed * dt;

	const drawn = getDrawnAt(playback, shown.d);
	shown.position = shown.slide ? getSlidPosition(shown, shown.slide, drawn.position, now) : drawn.position;
	if (drawn.heading != null) {
		shown.heading = shown.isHeaded ? turnTowards(shown.heading, drawn.heading, getTurnRate(shown.speed) * dt) : drawn.heading;
		shown.isHeaded = true;
	}

	return shown;
}

/**
 * Notes when the device went off the road and where, or when it came back
 */
function setOffRoad(playback: Playback, at: number, point: Point | undefined): void {
	const isAway = playback.offRoad !== null && playback.offRoad.until === Infinity;
	if (point) {
		playback.offRoad = {position: point, from: isAway && playback.offRoad ? playback.offRoad.from : at, until: Infinity};
	} else if (isAway && playback.offRoad) {
		playback.offRoad = {...playback.offRoad, until: at};
	}
}

/**
 * Gets where along the road the device was at time `t`, kept on the known road
 * and pulled to any stop it's coming to rest at
 */
function getDistanceAt(playback: Playback, t: number): number {
	const d = getTravelled(playback, t) + getOffsetAt(playback, t);
	return Math.min(Math.max(d + getPullTowardsStop(playback, d), playback.track[0].d), getKnownEnd(playback), getCoastEnd(playback, t));
}

/**
 * Gets how far to pull the device towards the stop it's coming to rest at, building
 * up as it nears the stop
 */
function getPullTowardsStop(playback: Playback, d: number): number {
	const resting = getResting(playback);
	if (resting == null) {
		return 0;
	}

	return (resting.stop - resting.rest) * Math.min(Math.max(1 - (resting.rest - d) / CONST.PLAYBACK.STOP_RAMP_METERS, 0), 1);
}

/**
 * Gets, for a device on a route coming to rest near a stop, where it would rest and
 * where it should stop instead
 */
function getResting(playback: Playback): Resting | null {
	const last = playback.speeds[playback.speeds.length - 1];
	if (!playback.isOnRoute || !last || last.speed >= CONST.PLAYBACK.RESTING_SPEED) {
		return null;
	}

	const rest = last.total + last.speed * CONST.PLAYBACK.COAST_SECONDS + getOffsetAt(playback, last.t);
	const stop = playback.stops.reduce(getNearer.bind(null, rest), null as number | null);

	return stop == null || Math.abs(stop - rest) > CONST.PLAYBACK.STOP_SNAP_METERS ? null : {rest, stop: stop - CONST.PLAYBACK.STOP_SHORT_METERS};
}

/**
 * Gets where the device must stop. That's the end of the known road, short of a
 * fork, at a stop it's resting at, or at a hold
 */
function getStopLine(playback: Playback): number {
	const end = getKnownEnd(playback), ahead = playback.ahead, last = playback.track[playback.track.length - 1];
	const isFork = !playback.isOnRoute && ahead.length > 1 && ahead[ahead.length - 1].d - last.d < CONST.PLAYBACK.AHEAD_LIMIT_METERS - 1;
	const resting = getResting(playback);
	const line = Math.min(isFork ? Math.max(end - CONST.PLAYBACK.CORNER_METERS, last.d) : end, resting ? resting.stop : Infinity);
	return playback.holdAt == null ? line : Math.min(line, Math.max(playback.holdAt, last.d));
}

/**
 * Whether the device was off the road at time `t`
 */
function isOffRoad(playback: Playback, t: number): boolean {
	return playback.offRoad !== null && t >= playback.offRoad.from && t < playback.offRoad.until;
}

/**
 * Slides the device to where the device rests off the road and keeps it there
 */
function drawRestingOffRoad(playback: Playback, shown: Shown, now: number): Shown {
	if (!shown.isAway) {
		shown.isAway = true;
		shown.slide = {from: shown.position, started: now};
	}

	const position = playback.offRoad ? playback.offRoad.position : shown.position;
	shown.speed = 0;
	shown.position = shown.slide ? getSlidPosition(shown, shown.slide, position, now) : position;

	return shown;
}

/**
 * Gets how fast the device may turn at a speed, in degrees per second
 */
function getTurnRate(speed: number): number {
	return Math.max(speed / CONST.PLAYBACK.TURN_RADIUS_METERS * 180 / Math.PI, CONST.PLAYBACK.SLOWEST_TURN_DEGREES);
}

/**
 * Gets where a sliding device is, easing out over the slide, and ends the slide
 * once it's done
 */
function getSlidPosition(shown: Shown, slide: Slide, position: Point, now: number): Point {
	const f = Math.min((now - slide.started) / (CONST.PLAYBACK.SLIDE_SECONDS * 1000), 1);
	const at = lerp(slide.from, position, 1 - (1 - f) ** 2);
	if (f === 1) {
		shown.slide = null;
	}

	return at;
}

/**
 * Gets whichever of `best` and `d` is nearer to `to`
 */
function getNearer(to: number, best: number | null, d: number): number {
	return best == null || Math.abs(d - to) < Math.abs(best - to) ? d : best;
}

export {drawDevice, setOffRoad};
