import CONST from "@src/CONST.ts";
import type Point from "@src/types/Point.ts";

/**
 * Converts degrees to radians
 */
function radians(degrees: number): number {
	return degrees * Math.PI / 180;
}

/**
 * Gets the distance between two points, in meters
 */
function distance(a: Point, b: Point): number {
	const dLatitude = radians(b.latitude - a.latitude), dLongitude = radians(b.longitude - a.longitude);
	const h = Math.sin(dLatitude / 2) ** 2 + Math.cos(radians(a.latitude)) * Math.cos(radians(b.latitude)) * Math.sin(dLongitude / 2) ** 2;
	return 2 * CONST.GEOMETRY.EARTH_RADIUS_METERS * Math.asin(Math.sqrt(h));
}

/**
 * Gets the direction from one point to another, in degrees clockwise from north
 */
function bearing(a: Point, b: Point): number {
	const y = Math.sin(radians(b.longitude - a.longitude)) * Math.cos(radians(b.latitude));
	const x = Math.cos(radians(a.latitude)) * Math.sin(radians(b.latitude)) - Math.sin(radians(a.latitude)) * Math.cos(radians(b.latitude)) * Math.cos(radians(b.longitude - a.longitude));
	return (Math.atan2(y, x) * 180 / Math.PI + 360) % 360;
}

/**
 * Gets the smaller angle between two headings, from 0 to 180 degrees
 */
function angleBetween(a: number, b: number): number {
	const d = Math.abs(a - b) % 360;
	return d > 180 ? 360 - d : d;
}

/**
 * Turns a heading towards a target, by no more than `most` degrees
 */
function turnTowards(heading: number, target: number, most: number): number {
	const difference = ((target - heading + 540) % 360) - 180;
	return (heading + Math.max(-most, Math.min(most, difference)) + 360) % 360;
}

/**
 * Gets the point a share `f` of the way from `a` to `b`
 */
function lerp(a: Point, b: Point, f: number): Point {
	return {latitude: a.latitude + (b.latitude - a.latitude) * f, longitude: a.longitude + (b.longitude - a.longitude) * f};
}

/**
 * Gets how far a point is from the nearest part of a line, in meters
 */
function offPolyline(line: Point[], p: Point): number {
	let best = Infinity;
	for (let i = 1; i < line.length; i++) {
		best =  Math.min(best, offSegment(line[i - 1], line[i], p));
	}

	return best;
}

/**
 * Gets how far a point is from the segment `a` to `b`, in meters
 */
function offSegment(a: Point, b: Point, p: Point): number {
	const perDegree = CONST.GEOMETRY.METERS_PER_DEGREE;
	const scale = Math.cos(radians(p.latitude)) * perDegree;
	const ax = (a.longitude - p.longitude) * scale;
	const ay = (a.latitude - p.latitude) * perDegree;

	const bx = (b.longitude - p.longitude) * scale;
	const by = (b.latitude - p.latitude) * perDegree;
	const dx = bx - ax, dy = by - ay, span = dx * dx + dy * dy;

	const f = span > 0 ? Math.min(Math.max(-(ax * dx + ay * dy) / span, 0), 1) : 0;
	return Math.hypot(ax + f * dx, ay + f * dy);
}

export {angleBetween, bearing, distance, lerp, offPolyline, offSegment, radians, turnTowards};
