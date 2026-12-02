import {readdirSync, readFileSync} from "node:fs";
import type {Atlas} from "./atlas.ts";
import {forgetDevice, reportFix} from "./atlas.ts";
import CONST from "./CONST.ts";

type Report = {
	/** How long after the trip starts the phone takes this report, in milliseconds */
	offsetMs: number;

	/** Where the phone says it is, north of the equator in degrees */
	latitude: number;

	/** Where the phone says it is, east of Greenwich in degrees */
	longitude: number;

	/** How far off the phone says it could be, in meters */
	accuracy: number;

	/** How fast the phone says it's moving, in meters per second */
	speed?: number;

	/** Which way the phone says it's moving, in degrees clockwise from north */
	heading?: number;
};

type TruePoint = {
	/** How long after the trip starts the car is here, in milliseconds */
	offsetMs: number;

	/** Where the car really is, north of the equator in degrees */
	latitude: number;

	/** Where the car really is, east of Greenwich in degrees */
	longitude: number;
};

type Trip = {
	/** The trip's file name without `.json` */
	id: string;

	/** The trip's name, such as "San Francisco: Twin Peaks" */
	name: string;

	/** What the phone in the car reports, in order */
	reports: Report[];

	/** Where the car really is, in order */
	truth: TruePoint[];
};

type Player = {
	/** Where the reports are sent */
	atlas: Atlas;

	/** The trip being played, if any */
	trip: Trip | null;

	/** When the trip started, in milliseconds since 1970 */
	startedAt: number;

	/** The index of the report to send next */
	nextReport: number;

	/** The wait before the next report, while a trip is playing */
	timer: ReturnType<typeof setTimeout> | null;
};

/**
 * Reads every trip in the `trips` folder
 */
function readTrips(): Map<string, Trip> {
	const folder = new URL("./trips/", import.meta.url);
	const trips = new Map<string, Trip>();
	for (const file of readdirSync(folder)) {
		if (file.endsWith(".json")) {
			const id = file.slice(0, -".json".length);
			trips.set(id, {...JSON.parse(readFileSync(new URL(file, folder), "utf8")), id});
		}
	}

	return trips;
}

/**
 * Creates a player with no trip playing
 */
function createPlayer(atlas: Atlas): Player {
	return {atlas, trip: null, startedAt: 0, nextReport: 0, timer: null};
}

/**
 * Plays a trip from its start, in place of any trip already playing. The
 * device is forgotten first, so atlas-server doesn't join this trip to the last
 */
async function startTrip(player: Player, trip: Trip): Promise<void> {
	stopTrip(player);
	await forgetDevice(player.atlas, CONST.DEVICE);

	player.trip = trip;
	player.startedAt = Date.now();
	player.nextReport = 0;
	setNextReport(player);
}

/**
 * Stops the trip that's playing, if any
 */
function stopTrip(player: Player): void {
	if (player.timer) {
		clearTimeout(player.timer);
	}

	player.trip = null;
	player.timer = null;
}

/**
 * Gets how long the trip has been playing, in milliseconds, or null when none is
 */
function getElapsed(player: Player): number | null {
	return player.trip ? Date.now() - player.startedAt : null;
}

/**
 * Waits until the next report is due, or stops when the trip is over
 */
function setNextReport(player: Player): void {
	const report = player.trip?.reports[player.nextReport];
	if (!report) {
		return stopTrip(player);
	}

	player.timer = setTimeout(sendReport.bind(null, player, report), Math.max(player.startedAt + report.offsetMs - Date.now(), 0));
}

/**
 * Sends a report to atlas-server as if the phone had just taken it
 */
function sendReport(player: Player, report: Report): void {
	const fix = {at: player.startedAt + report.offsetMs, latitude: report.latitude, longitude: report.longitude, accuracy: report.accuracy, speed: report.speed, heading: report.heading};
	reportFix(player.atlas, CONST.DEVICE, fix)
		.then(logRejected)
		.catch(logError);

	player.nextReport++;
	setNextReport(player);
}

/**
 * Logs why atlas-server didn't use a report, when it didn't
 */
function logRejected(reported: {rejected?: {reason: string}}): void {
	if (reported.rejected) {
		console.log(`atlas-server didn't use a report: ${reported.rejected.reason}`);
	}
}

/**
 * Logs a report that couldn't be sent
 */
function logError(error: Error): void {
	console.error(`couldn't send a report: ${error.message}`);
}

export type {Player, Trip};
export {createPlayer, getElapsed, readTrips, startTrip, stopTrip};
