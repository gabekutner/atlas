import CONST from "@src/CONST.ts";
import type Point from "@src/types/Point.ts";

type Read = {
	/** The number read */
	value: number;

	/** Where the next number starts */
	next: number;
};

/**
 * Gets the points in a line encoded in Google's polyline format, which the
 * server uses for routes
 */
function decodePolyline(encodedPolyline: string): Point[] {
	const points: Point[] = [];
	let at = 0, latitude = 0, longitude = 0;

	while (at < encodedPolyline.length) {
		const dLatitude = readNumber(encodedPolyline, at), dLongitude = readNumber(encodedPolyline, dLatitude.next);
		latitude += dLatitude.value;
		longitude += dLongitude.value;
		at = dLongitude.next;
		points.push({latitude: latitude / CONST.GEOMETRY.POLYLINE_PRECISION, longitude: longitude / CONST.GEOMETRY.POLYLINE_PRECISION});
	}

	return points;
}

/**
 * Reads one number from an encoded polyline, starting at `from`
 */
function readNumber(encodedPolyline: string, from: number): Read {
	let result = 0, shift = 0, at = from, byte = 0x20;

	while (byte >= 0x20 && at < encodedPolyline.length) {
		byte = encodedPolyline.charCodeAt(at++) - 63;
		result |= (byte & 0x1f) << shift;
		shift += 5;
	}

	return {value: result & 1 ? ~(result >> 1) : result >> 1, next: at};
}

export default decodePolyline;
