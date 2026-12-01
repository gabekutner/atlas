import type {Message} from "@connection/messages.ts";
import {listenForSilence} from "./closing.ts";
import {planTokenRenewal, renewToken} from "./renewal.ts";
import {subscribeDevices} from "./subscriptions.ts";
import type {Attempt} from "./types.ts";

/**
 * Handles a message from the server. Authorizations and refusals are handled
 * here, then the message goes to the host
 */
function handleMessage(attempt: Attempt, data: string): void {
	if (attempt.isEnded) {
		return;
	}

	listenForSilence(attempt);

	const message = parseMessage(data);
	if (message?.type === "authorized") {
		handleAuthorized(attempt, Date.parse(message.expires ?? ""));
	}

	if (message?.type === "error" && message.devices) {
		handleRefused(attempt, message.devices);
	}

	if (message) {
		attempt.host.onMessage(message);
	}
}

/**
 * On the first authorization, subscribes to every watched device. On later ones,
 * to any not yet subscribed
 */
function handleAuthorized(attempt: Attempt, expires: number): void {
	const firstAuthorization = !attempt.isAuthorized;
	attempt.isAuthorized = true;
	attempt.host.setAuthorized(expires);

	const missingDevices: string[] = [];
	for (const device of attempt.host.getWatchedDevices()) {
		if (firstAuthorization || !attempt.subscribed.has(device)) {
			missingDevices.push(device);
		}
	}

	if (firstAuthorization) {
		attempt.subscribed.clear();
	}

	subscribeDevices(attempt, missingDevices);
	planTokenRenewal(attempt, expires);
}

/**
 * Asks once for a token that lists the refused devices, and reports them if
 * they're refused again
 */
function handleRefused(attempt: Attempt, devices: string[]): void {
	const freshDevices: string[] = [];
	for (const device of devices) {
		attempt.subscribed.delete(device);
		if (!attempt.retried.has(device)) {
			freshDevices.push(device);
			attempt.retried.add(device);
		}
	}

	if (freshDevices.length === 0) {
		return attempt.host.onRefused(devices);
	}

	renewToken(attempt);
}

/**
 * Reads a message, or null when it isn't JSON
 */
function parseMessage(data: string): Message | null {
	try {
		return JSON.parse(data) as Message;
	} catch {
		return null;
	}
}

export default handleMessage;
