import Constants from "expo-constants";
import CONST from "@src/CONST";
import type BackendState from "@src/types/BackendState";
import type Trip from "@src/types/Trip";
import type TripSummary from "@src/types/TripSummary";

/**
 * Gets the address of the computer running atlas-server and the example's
 * backend, which is the one the app was loaded from
 */
function getHost(): string {
	return (Constants.expoConfig?.hostUri ?? "localhost").split(":")[0];
}

/**
 * Gets the address of atlas-server's watch WebSocket. In production it would be
 * something like `wss://maps.yourapp.com/subscribe`
 */
function getAtlasURL(): string {
	return `ws://${getHost()}:${CONST.ATLAS_PORT}/subscribe`;
}

/**
 * Calls the example's backend and gets its answer
 */
async function callBackend<Answer>(path: string, method = "GET"): Promise<Answer> {
	const response = await fetch(`http://${getHost()}:${CONST.BACKEND_PORT}${path}`, {method});
	if (!response.ok) {
		throw new Error(`the backend answered ${response.status} to ${path}`);
	}

	return (await response.json()) as Answer;
}

/**
 * Asks the backend for a token that lets this app watch the devices.
 * atlas-server won't stream a device to a viewer without one
 */
function fetchAuthorizationToken(devices: string[]): Promise<string> {
	return callBackend<{token: string}>(`/token?devices=${encodeURIComponent(devices.join(","))}`)
		.then((answer) => answer.token);
}

/**
 * Asks the backend which device to watch and the trip it's on, trying again
 * every 2 seconds until it answers
 */
async function fetchState(): Promise<BackendState> {
	for (;;) {
		try {
			return await callBackend<BackendState>("/state");
		} catch {
			await new Promise((resolve) => setTimeout(resolve, CONST.RETRY_MS));
		}
	}
}

/**
 * Asks the backend for the trips it can play
 */
function fetchTrips(): Promise<TripSummary[]> {
	return callBackend<TripSummary[]>("/trips");
}

/**
 * Asks the backend for a trip's reports and real positions
 */
function fetchTrip(id: string): Promise<Trip> {
	return callBackend<Trip>(`/trips/${id}`);
}

/**
 * Tells the backend to start playing a trip
 */
function startTrip(id: string): Promise<BackendState> {
	return callBackend<BackendState>(`/trips/${id}/start`, "POST");
}

/**
 * Tells the backend to stop the trip that's playing
 */
function stopTrip(): Promise<BackendState> {
	return callBackend<BackendState>("/stop", "POST");
}

export {fetchAuthorizationToken, fetchState, fetchTrip, fetchTrips, getAtlasURL, startTrip, stopTrip};
