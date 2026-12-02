import type {IncomingMessage, ServerResponse} from "node:http";
import {createServer} from "node:http";
import CONST from "./CONST.ts";
import {signToken} from "./token.ts";
import type {Player, Trip} from "./trips.ts";
import {getElapsed, startTrip, stopTrip} from "./trips.ts";

type Backend = {
	/** Every trip that can be played, by its ID */
	trips: Map<string, Trip>;

	/** Plays one trip at a time */
	player: Player;

	/** atlas-server's `ATLAS_WATCH_SECRET`, which signs viewer tokens */
	watchSecret: string;
};

/**
 * Starts the HTTP server the app calls
 */
function startServer(backend: Backend, port: number): void {
	createServer(handleRequest.bind(null, backend)).listen(port, "0.0.0.0");
}

/**
 * Answers one request from the app
 */
async function handleRequest(backend: Backend, request: IncomingMessage, response: ServerResponse): Promise<void> {
	const url = new URL(request.url ?? "/", "http://backend");
	const [, section, id, action] = url.pathname.split("/");
	const trip = backend.trips.get(id ?? "");

	if (request.method === "GET" && url.pathname === "/token") {
		return respond(response, 200, {token: signToken(backend.watchSecret, getDevices(url))});
	}

	if (request.method === "GET" && url.pathname === "/state") {
		return respond(response, 200, getState(backend));
	}

	if (request.method === "GET" && url.pathname === "/trips") {
		return respond(response, 200, [...backend.trips.values()].map(getSummary));
	}

	if (request.method === "POST" && url.pathname === "/stop") {
		stopTrip(backend.player);
		return respond(response, 200, getState(backend));
	}

	if (request.method === "GET" && section === "trips" && trip && !action) {
		return respond(response, 200, trip);
	}

	if (request.method === "POST" && section === "trips" && trip && action === "start") {
		return startTrip(backend.player, trip)
			.then(respondState.bind(null, backend, response))
			.catch(respondError.bind(null, response));
	}

	respond(response, 404, {error: "not found"});
}

/**
 * Gets the devices a token is asked for. A real backend would check here that
 * whoever is asking is allowed to watch them
 */
function getDevices(url: URL): string[] {
	return (url.searchParams.get("devices") ?? "").split(",").filter(Boolean);
}

/**
 * Gets which device to watch, the trip it's on and how long it's been on it
 */
function getState(backend: Backend): object {
	return {device: CONST.DEVICE, trip: backend.player.trip?.id ?? null, elapsedMs: getElapsed(backend.player)};
}

/**
 * Gets a trip without its points, for the list of trips
 */
function getSummary(trip: Trip): object {
	return {id: trip.id, name: trip.name, seconds: Math.round(trip.reports[trip.reports.length - 1].offsetMs / 1000)};
}

/**
 * Answers with where the backend stands
 */
function respondState(backend: Backend, response: ServerResponse): void {
	respond(response, 200, getState(backend));
}

/**
 * Answers that atlas-server couldn't be reached
 */
function respondError(response: ServerResponse, error: Error): void {
	respond(response, 502, {error: error.message});
}

/**
 * Answers with JSON
 */
function respond(response: ServerResponse, status: number, body: object): void {
	response.writeHead(status, {"Content-Type": "application/json"}).end(JSON.stringify(body));
}

export type {Backend};
export {startServer};
