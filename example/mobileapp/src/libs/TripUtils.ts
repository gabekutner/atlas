import type {Point} from "@gabekutner/react-native-atlas";
import type {TimedPoint} from "@src/types/Trip";

/**
 * Gets the points between two moments of a trip
 */
function getPointsBetween(points: TimedPoint[], fromMs: number, untilMs: number): TimedPoint[] {
	return points.filter((point) => point.offsetMs > fromMs && point.offsetMs <= untilMs);
}

/**
 * Gets where the car really was at a moment of a trip, or null before it starts
 */
function getRealLocation(truth: TimedPoint[], atMs: number): Point | null {
	const nextIndex = truth.findIndex((point) => point.offsetMs > atMs);
	if (nextIndex === 0 || truth.length === 0) {
		return null;
	}

	if (nextIndex === -1) {
		return truth[truth.length - 1];
	}

	const before = truth[nextIndex - 1], after = truth[nextIndex];
	const fraction = (atMs - before.offsetMs) / (after.offsetMs - before.offsetMs);

	return {latitude: before.latitude + (after.latitude - before.latitude) * fraction, longitude: before.longitude + (after.longitude - before.longitude) * fraction};
}

export {getPointsBetween, getRealLocation};
