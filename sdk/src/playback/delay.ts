import CONST from "@src/CONST.ts";
import {getTravelled} from "./speed.ts";
import type {Late, Playback} from "./types.ts";

/**
 * Gets the time being drawn, which is `now` less the delay
 */
function getPlaybackTime(playback: Playback, now: number): number {
	return now - (playback.delay ?? playback.least) * 1000;
}

/**
 * Adds how late an update arrived, unless a backlog is still arriving after an outage
 */
function addLateness(playback: Playback, at: number): void {
	const now = playback.now;
	if (now < playback.catchingUp) {
		return;
	}

	playback.lateness = [...playback.lateness, {t: now, late: (now - at) / 1000}].filter(isWithin.bind(null, now - CONST.PLAYBACK.LATE_WINDOW_SECONDS * 1000));
}

/**
 * Moves the delay a little towards what it should be, so it changes slowly
 * enough not to be seen
 */
function updateDelay(playback: Playback, dt: number): void {
	const wanted = getWantedDelay(playback), drift = CONST.PLAYBACK.DELAY_DRIFT * dt;
	playback.delay = playback.delay == null ? wanted : playback.delay + Math.min(Math.max(wanted - playback.delay, -drift), drift);
}

/**
 * Gets when the device left the road it was last matched to, once it had
 * travelled a little past `from`
 */
function getTimeLeftRoad(playback: Playback, from: number, until: number): number {
	const start = getTravelled(playback, from);
	for (const s of playback.speeds) {
		if (s.t > from && s.t < until && s.total - start > CONST.PLAYBACK.LEFT_ROAD_METERS) {
			return s.t;
		}
	}

	return until;
}

/**
 * Gets the delay that nine in ten recent updates arrived within, plus a margin,
 * kept between the minimum and the longest delay
 */
function getWantedDelay(playback: Playback): number {
	const lates = playback.lateness.map(getLate).sort(compareNumbers);
	const late = lates.length ? lates[Math.floor(lates.length * 0.9)] + CONST.PLAYBACK.LATE_MARGIN_SECONDS : 0;
	return Math.min(Math.max(playback.least, late), Math.max(playback.least, CONST.PLAYBACK.LONGEST_DELAY_SECONDS));
}

/**
 * Whether an update arrived at or after `since`
 */
function isWithin(since: number, entry: Late): boolean {
	return entry.t >= since;
}

/**
 * Gets how late an update arrived
 */
function getLate(entry: Late): number {
	return entry.late;
}

/**
 * Sorts numbers smallest first
 */
function compareNumbers(a: number, b: number): number {
	return a - b;
}

export {addLateness, getPlaybackTime, getTimeLeftRoad, updateDelay};
