import CONST from "@src/CONST.ts";
import type {Playback} from "./types.ts";

/**
 * Adds a reported speed, keeping a running total of the distance travelled
 */
function addSpeed(playback: Playback, at: number, reported: number): void {
	const speeds = playback.speeds, last = speeds[speeds.length - 1], speed = reported < CONST.PLAYBACK.STILL_SPEED ? 0 : reported;
	if (last && at <= last.t) {
		return;
	}

	const total = last ? last.total + (last.speed + speed) / 2 * (at - last.t) / 1000 : 0;
	playback.speeds = [...speeds, {t: at, speed, total}].filter(isRecent.bind(null, at));
}

/**
 * Gets the distance travelled by time `t`. Past the last report, the device slows
 * to a stop, or carries on at speed when the road ahead is clear
 */
function getTravelled(playback: Playback, t: number): number {
	const speeds = playback.speeds;
	if (speeds.length === 0 || t <= speeds[0].t) {
		return speeds.length ? speeds[0].total : 0;
	}

	for (let i = 1; i < speeds.length; i++) {
		if (t <= speeds[i].t) {
			const a = speeds[i - 1], seconds = (t - a.t) / 1000, span = (speeds[i].t - a.t) / 1000;
			const speed = a.speed + (speeds[i].speed - a.speed) * (span > 0 ? seconds / span : 1);
			return a.total + (a.speed + speed) / 2 * seconds;
		}
	}

	const last = speeds[speeds.length - 1], coast = CONST.PLAYBACK.COAST_SECONDS * 1000;
	if (isCoasting(playback, t)) {
		return last.total + Math.min(last.speed, playback.limit) * (t - last.t) / 1000;
	}

	return last.total + last.speed * CONST.PLAYBACK.COAST_SECONDS * (1 - Math.exp(-(t - last.t) / coast));
}

/**
 * Gets the speed at time `t`, from the distance travelled around it
 */
function getReportedSpeed(playback: Playback, t: number): number {
	return (getTravelled(playback, t + 250) - getTravelled(playback, t - 250)) * 2;
}

/**
 * Whether the device carries on at speed past the last report. Like if it's fast,
 * it isn't slowing, and the road ahead is clear
 */
function isCoasting(playback: Playback, t: number): boolean {
	const speeds = playback.speeds, last = speeds[speeds.length - 1], before = speeds[speeds.length - 2];
	return Boolean(last) && t > last.t && playback.clearEnd != null && last.speed >= CONST.PLAYBACK.CRUISE_SPEED && (!before || last.speed > before.speed - CONST.PLAYBACK.CRUISE_SLOWING);
}

/**
 * Gets how far a device carrying on at speed may go, which is up to the corner
 * before the end of the clear road
 */
function getCoastEnd(playback: Playback, t: number): number {
	return isCoasting(playback, t) && playback.clearEnd != null ? Math.max(playback.clearEnd - CONST.PLAYBACK.CORNER_METERS, playback.track[playback.track.length - 1].d) : Infinity;
}

/**
 * Gets how far the matched positions near time `t` were from the distance
 * worked out from speeds, weighting the closest in time the most
 */
function getOffsetAt(playback: Playback, t: number): number {
	let weighted = 0, weights = 0;
	for (const a of playback.anchors) {
		const w = Math.exp(-(((t - a.t) / (CONST.PLAYBACK.ANCHOR_SECONDS * 1000)) ** 2));
		weighted += w * a.offset;
		weights += w;
	}

	return weights > 1e-6 ? weighted / weights : playback.anchors.length ? playback.anchors[playback.anchors.length - 1].offset : 0;
}

/**
 * Whether something timed at `point.t` is recent enough to keep
 */
function isRecent(now: number, point: {t: number}): boolean {
	return now - point.t < CONST.PLAYBACK.KEEP_SECONDS * 1000;
}

export {addSpeed, getCoastEnd, getOffsetAt, getReportedSpeed, getTravelled, isRecent};
