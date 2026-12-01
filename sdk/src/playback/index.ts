import type {Matched, Tracked} from "@connection/messages.ts";
import {distance} from "@geometry/index.ts";
import decodePolyline from "@geometry/polyline.ts";
import CONST from "@src/CONST.ts";
import {addLateness, getPlaybackTime, getTimeLeftRoad, updateDelay} from "./delay.ts";
import {drawDevice, setOffRoad} from "./draw.ts";
import {addSpeed, getReportedSpeed, getTravelled, isRecent} from "./speed.ts";
import {extendTrack, getDistanceAlong, getRouteFrom, keepRoadUnderDevice, measureOnwards, restartTrack, toPoint} from "./track.ts";
import type {Drawn, Playback} from "./types.ts";

/**
 * Creates a playback that draws nothing until its first update
 */
function createPlayback(minimumDelaySeconds?: number): Playback {
	return {least: minimumDelaySeconds ?? CONST.PLAYBACK.LEAST_DELAY_SECONDS, delay: null, shown: null, track: [], ahead: [], route: [], offRoad: null, clearEnd: null, limit: Infinity, isOnRoute: false, stops: [], holdAt: null, speeds: [], anchors: [], lastFrame: 0, lateness: [], lastArrival: 0, catchingUp: 0, now: 0};
}

/**
 * Adds an update that arrived at `now`, on the device's clock
 */
function addUpdate(playback: Playback, tracked: Tracked, now: number): void {
	const outage = CONST.PLAYBACK.OUTAGE_SECONDS * 1000;
	playback.now = now;
	playback.catchingUp = playback.lastArrival && now - playback.lastArrival > outage ? now + outage : playback.catchingUp;
	playback.lastArrival = now;

	addSpeed(playback, now, tracked.now.speed ?? 0);
	setOffRoad(playback, now, tracked.offRoad);
	if (tracked.matched) {
		addMatched(playback, tracked.matched);
	}
}

/**
 * Gets where to draw the device at `now`, or null until the device has been seen
 * for as long as it's drawn behind
 */
function drawFrame(playback: Playback, now: number): Drawn | null {
	playback.now = now;
	const dt = playback.lastFrame ? Math.min((now - playback.lastFrame) / 1000, 0.1) : 0;
	playback.lastFrame = now;

	if (playback.track.length === 0 || (!playback.shown && getPlaybackTime(playback, now) < playback.track[0].t)) {
		return null;
	}

	updateDelay(playback, dt);
	const shown = drawDevice(playback, now, dt);

	return {position: toPoint(shown.position), heading: shown.heading, speed: shown.speed, route: getRouteFrom(playback, shown)};
}

/**
 * Adds the road a matched update drove, and takes the road ahead, the route and
 * the stops from it
 */
function addMatched(playback: Playback, matched: Matched): void {
	const at = Date.parse(matched.at), position = matched.position;
	const last = playback.track[playback.track.length - 1];
	addLateness(playback, playback.isOnRoute ? playback.now : last && !matched.jump ? getTimeLeftRoad(playback, last.t, at) : at);

	const road = [...(matched.path ?? []), position];
	if (!last || matched.jump) {
		restartTrack(playback, position, at, Math.max(last ? last.d : 0, playback.shown ? playback.shown.d : 0));
	} else if (at > last.t && distance(last, road[0]) > CONST.PLAYBACK.JOIN_METERS) {
		restartTrack(playback, road[0], at, Math.max(last.d, playback.shown ? playback.shown.d : 0));
		extendTrack(playback, road.slice(1), at);
	} else if (at > last.t) {
		extendTrack(playback, road, at);
	}

	const end = playback.track[playback.track.length - 1];
	const anchors = getReportedSpeed(playback, at) >= CONST.PLAYBACK.ANCHOR_SPEED || playback.anchors.length === 0 ? [...playback.anchors, {t: at, offset: end.d - getTravelled(playback, at)}] : playback.anchors;
	playback.anchors = anchors.filter(isRecent.bind(null, at));
	playback.track = playback.track.filter(isRecent.bind(null, at));
	const before = last ? [last, ...playback.ahead] : [];
	playback.ahead = measureOnwards(playback, matched.ahead ?? []);
	playback.route = matched.progress?.polyline ? measureOnwards(playback, decodePolyline(matched.progress.polyline)) : [];
	playback.clearEnd = matched.clear && matched.clear > 0 ? end.d + matched.clear : null;
	playback.limit = matched.road?.speedLimit && matched.road.speedLimit > 0 ? matched.road.speedLimit : Infinity;
	playback.isOnRoute = Boolean(matched.onRoute);
	playback.stops = (matched.stops ?? []).map(getDistanceAlong.bind(null, playback)).filter(isNumber);
	playback.holdAt = playback.ahead.length ? null : playback.holdAt;
	keepRoadUnderDevice(playback, before);
}

/**
 * Whether a stop was close enough to the road to get a distance along it
 */
function isNumber(value: number | null): value is number {
	return typeof value === "number";
}

export type {Drawn, Playback};
export {addUpdate, createPlayback, drawFrame};
