import CONST from "@src/CONST.ts";
import {endAttempt, finishAttempt, listenForSilence} from "./closing.ts";
import handleMessage from "./received.ts";
import sendMessage from "./sendMessage.ts";
import {subscribeDevices, unsubscribeDevices} from "./subscriptions.ts";
import type {Attempt, AttemptHost} from "./types.ts";

/**
 * Creates an attempt that reports to `host`. Nothing opens until `beginAttempt`
 */
function createAttempt(host: AttemptHost): Attempt {
	return {host, socket: null, token: "", subscribed: new Set(), retried: new Set(), isAuthorized: false, isEnded: false, silence: null, renewal: null};
}

/**
 * Opens the socket with the kept token if it's still good, otherwise asks for a
 * token first
 */
function beginAttempt(attempt: Attempt): void {
	const token = attempt.host.getUsableToken();
	if (token !== null) {
		return openSocket(attempt, token);
	}

	const devices = attempt.host.getWatchedDevices();
	attempt.host.fetchAuthorizationToken(devices)
		.then(handleTokenFetched.bind(null, attempt, devices), handleTokenFailed.bind(null, attempt, devices));
}

/**
 * Opens the socket with the fetched token, unless the attempt ended while
 * it was being fetched
 */
function handleTokenFetched(attempt: Attempt, devices: string[], token: string): void {
	attempt.host.onAuthorization({success: true, devices});
	if (!attempt.isEnded) {
		openSocket(attempt, token);
	}
}

/**
 * Ends the attempt as unreachable, so the host waits and tries again
 */
function handleTokenFailed(attempt: Attempt, devices: string[], error: unknown): void {
	attempt.host.onAuthorization({success: false, devices, error: error instanceof Error ? error.message : String(error)});
	finishAttempt(attempt, CONST.CLOSE_CODE.UNREACHABLE);
}

/**
 * Keeps the token and opens the socket, starting the wait for its first message
 */
function openSocket(attempt: Attempt, token: string): void {
	attempt.token = token;
	attempt.host.setToken(token);
	listenForSilence(attempt);
	attempt.socket = attempt.host.transport(attempt.host.url, {opened: handleOpened.bind(null, attempt), received: handleMessage.bind(null, attempt), closed: finishAttempt.bind(null, attempt)});
}

/**
 * Authorizes as soon as the socket opens
 */
function handleOpened(attempt: Attempt): void {
	sendMessage(attempt, {type: "authorize", token: attempt.token});
}

export type {Attempt, AttemptHost};
export {beginAttempt, createAttempt, endAttempt, subscribeDevices, unsubscribeDevices};
