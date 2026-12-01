import {angleBetween, bearing, distance, lerp, offPolyline, offSegment} from "@geometry/index.ts";
import CONST from "@src/CONST.ts";
import type Point from "@src/types/Point.ts";
import type {Along, Bend, Playback, Shown} from "./types.ts";

/**
 * Starts the road over at a point, such as when the device turns up somewhere new
 */
function restartTrack(playback: Playback, position: Point, at: number, d: number): void {
	playback.track = [{...position, d, t: at}];
	playback.anchors = [];
	if (playback.shown) {
		playback.shown.d = d;
		playback.shown.slide = {from: playback.shown.position, started: playback.now};
	}
}

/**
 * Adds the newly driven road to the end of the road so far
 */
function extendTrack(playback: Playback, road: Point[], at: number): void {
	const last = playback.track[playback.track.length - 1];
	const points = tidyRoad([last, ...road]).slice(1);
	for (let i = 0; i < points.length; i++) {
		playback.track.push({...points[i], d: last.d + getLengthFrom(points, last, i), t: at});
	}

	if (points.length === 0) {
		playback.track.push({...last, t: at});
	}
}

/**
 * Measures road that carries on from the end of the road so far
 */
function measureOnwards(playback: Playback, road: Point[]): Along[] {
	const last = playback.track[playback.track.length - 1];
	const points = tidyRoad([last, ...road]).slice(1);
	return points.map(getAlongFrom.bind(null, points, last));
}

/**
 * Handles the device being drawn past the end of the new road. If the device is
 * still on the old road ahead, keeps that road and brakes to a hold. Otherwise
 * slides the device back onto the road
 */
function keepRoadUnderDevice(playback: Playback, before: Along[]): void {
	const shown = playback.shown, end = getKnownEnd(playback);
	if (!shown || shown.d <= end) {
		return;
	}

	const last = playback.track[playback.track.length - 1];
	if (before.length > 1 && offPolyline(before, last) < CONST.PLAYBACK.KEEP_ROAD_METERS) {
		playback.ahead = [...playback.ahead.filter(isBefore.bind(null, before[before.length - 1].d)), ...before.filter(isAfter.bind(null, last.d))];
		playback.ahead.sort(compareDistances);
		playback.holdAt = shown.d + shown.speed ** 2 / (2 * CONST.PLAYBACK.BRAKING);
		return;
	}

	if (shown.d - end > CONST.PLAYBACK.SLIDE_BACK_METERS) {
		shown.slide = {from: shown.position, started: playback.now};
		shown.d = end;
	}
}

/**
 * Gets how far along the known road ends
 */
function getKnownEnd(playback: Playback): number {
	const ahead = playback.ahead, track = playback.track;
	return ahead.length ? ahead[ahead.length - 1].d : track[track.length - 1].d;
}

/**
 * Gets the road driven and the road ahead, end to end
 */
function getKnownRoad(playback: Playback): Along[] {
	return playback.ahead.length ? [...playback.track, ...playback.ahead] : playback.track;
}

/**
 * Gets the point a distance `d` along the known road
 */
function getPointAt(playback: Playback, d: number): Point {
	const road = getKnownRoad(playback);
	if (d <= road[0].d) {
		return road[0];
	}

	for (let i = 1; i < road.length; i++) {
		if (d <= road[i].d) {
			const length = road[i].d - road[i - 1].d;
			return lerp(road[i - 1], road[i], length > 0 ? (d - road[i - 1].d) / length : 1);
		}
	}

	return road[road.length - 1];
}

/**
 * Gets where to draw the device a distance `d` along the road, and its heading,
 * rounding any corner it's on
 */
function getDrawnAt(playback: Playback, d: number): Bend {
	const road = getKnownRoad(playback);
	for (let i = 1; i < road.length - 1; i++) {
		const v = road[i];
		if (Math.abs(d - v.d) >= CONST.PLAYBACK.CORNER_METERS || !isCorner(road, i)) {
			continue;
		}

		const reach = Math.min(CONST.PLAYBACK.CORNER_METERS, getStraightBefore(road, i) / 2, getStraightAfter(road, i) / 2);
		if (Math.abs(d - v.d) < reach && reach >= 1) {
			return getOnCorner(getPointAt(playback, v.d - reach), v, getPointAt(playback, v.d + reach), (d - (v.d - reach)) / (2 * reach));
		}
	}

	return {position: getPointAt(playback, d), heading: getHeadingAt(playback, d)};
}

/**
 * Gets the heading of the road a distance `d` along it, or null where the road
 * is too short to tell
 */
function getHeadingAt(playback: Playback, d: number): number | null {
	const track = playback.track, end = getKnownEnd(playback);
	const a = getPointAt(playback, Math.max(d - CONST.PLAYBACK.HEADING_LOOK_METERS, track[0].d)), b = getPointAt(playback, Math.min(d + CONST.PLAYBACK.HEADING_LOOK_METERS, end));
	return distance(a, b) >= 1 ? bearing(a, b) : null;
}

/**
 * Gets how far along the known road a point is, or null when it's too far from
 * the road
 */
function getDistanceAlong(playback: Playback, p: Point): number | null {
	const road = getKnownRoad(playback);
	let best: number = CONST.PLAYBACK.STOP_ON_ROAD_METERS, along = null;
	for (let i = 1; i < road.length; i++) {
		const off = offSegment(road[i - 1], road[i], p);
		if (off <= best) {
			const length = road[i].d - road[i - 1].d, reach = distance(road[i - 1], p);
			best = off;
			along = road[i - 1].d + Math.min(Math.sqrt(Math.max(reach * reach - off * off, 0)), length);
		}
	}

	return along;
}

/**
 * Gets the rest of the route from where the device is drawn, or nothing without a
 * route
 */
function getRouteFrom(playback: Playback, shown: Shown): Point[] {
	if (playback.route.length === 0) {
		return [];
	}

	return [shown.position, ...[...playback.track, ...playback.route].filter(isAfter.bind(null, shown.d))].map(toPoint);
}

/**
 * Copies just the coordinates, leaving out road distances and times
 */
function toPoint(point: Point): Point {
	return {latitude: point.latitude, longitude: point.longitude};
}

/**
 * Drops points too close together and out-and-back spikes
 */
function tidyRoad(road: Point[]): Point[] {
	const kept = [road[0]];
	for (let i = 1; i < road.length; i++) {
		const last = i === road.length - 1;
		if (!last && distance(kept[kept.length - 1], road[i]) < CONST.PLAYBACK.TIDY_METERS) {
			continue;
		}

		if (kept.length > 1 && isSpike(kept[kept.length - 2], kept[kept.length - 1], road[i])) {
			kept.pop();
		}

		if (distance(kept[kept.length - 1], road[i]) > 0.5 || last && kept.length === 1) {
			kept.push(road[i]);
		}
	}

	return kept;
}

/**
 * Whether `b` is the tip of a short out-and-back spike between `a` and `c`
 */
function isSpike(a: Point, b: Point, c: Point): boolean {
	const out = distance(a, b), back = distance(b, c);
	return out > 0.5 && back > 0.5 && Math.min(out, back) < CONST.PLAYBACK.SPIKE_METERS && angleBetween(bearing(a, b), bearing(b, c)) > CONST.PLAYBACK.SPIKE_DEGREES;
}

/**
 * Measures how far along the road the `i`th point carries on from `last`
 */
function getAlongFrom(points: Point[], last: Along, point: Point, i: number): Along {
	return {...point, d: last.d + getLengthFrom(points, last, i)};
}

/**
 * Gets the length of road from `last` through `points` up to the `i`th
 */
function getLengthFrom(points: Point[], last: Point, i: number): number {
	let length = distance(last, points[0]);
	for (let k = 1; k <= i; k++) {
		length += distance(points[k - 1], points[k]);
	}

	return length;
}

/**
 * Whether the road bends sharply enough at `i` to round it as a corner
 */
function isCorner(road: Point[], i: number): boolean {
	return i > 0 && i < road.length - 1 && angleBetween(bearing(road[i - 1], road[i]), bearing(road[i], road[i + 1])) >= CONST.PLAYBACK.CORNER_DEGREES;
}

/**
 * Gets the length of straight road before the corner at `i`
 */
function getStraightBefore(road: Along[], i: number): number {
	let k = i - 1;
	while (k > 0 && !isCorner(road, k)) {
		k--;
	}

	return road[i].d - road[k].d;
}

/**
 * Gets the length of straight road after the corner at `i`
 */
function getStraightAfter(road: Along[], i: number): number {
	let k = i + 1;
	while (k < road.length - 1 && !isCorner(road, k)) {
		k++;
	}

	return road[k].d - road[i].d;
}

/**
 * Gets a point a share `f` of the way around a corner from `a` through `b` to
 * `c`, as a smooth curve
 */
function getOnCorner(a: Point, b: Point, c: Point, f: number): Bend {
	const position = {latitude: (1 - f) ** 2 * a.latitude + 2 * (1 - f) * f * b.latitude + f ** 2 * c.latitude, longitude: (1 - f) ** 2 * a.longitude + 2 * (1 - f) * f * b.longitude + f ** 2 * c.longitude};
	const along = {latitude: position.latitude + (1 - f) * (b.latitude - a.latitude) + f * (c.latitude - b.latitude), longitude: position.longitude + (1 - f) * (b.longitude - a.longitude) + f * (c.longitude - b.longitude)};
	return {position, heading: bearing(position, along)};
}

/**
 * Whether a point on the road comes before `d`
 */
function isBefore(d: number, point: Along): boolean {
	return point.d < d;
}

/**
 * Whether a point on the road comes clearly after `d`
 */
function isAfter(d: number, point: Along): boolean {
	return point.d > d + 0.5;
}

/**
 * Sorts points on the road nearest first
 */
function compareDistances(a: Along, b: Along): number {
	return a.d - b.d;
}

export {extendTrack, getDistanceAlong, getDrawnAt, getKnownEnd, getKnownRoad, getPointAt, getRouteFrom, keepRoadUnderDevice, measureOnwards, restartTrack, toPoint};
