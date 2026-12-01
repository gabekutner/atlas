import sendMessage from "./sendMessage.ts";
import type {Attempt} from "./types.ts";

/**
 * Subscribes to the devices this socket hasn't subscribed to yet. They're sent
 * once the socket is authorized
 */
function subscribeDevices(attempt: Attempt, devices: string[]): void {
	const freshDevices: string[] = [];
	for (const device of devices) {
		if (!attempt.subscribed.has(device)) {
			freshDevices.push(device);
			attempt.subscribed.add(device);
		}
	}

	if (attempt.isAuthorized && freshDevices.length > 0) {
		sendMessage(attempt, {type: "subscribe", devices: freshDevices});
	}
}

/**
 * Unsubscribes from the devices this socket has subscribed to
 */
function unsubscribeDevices(attempt: Attempt, devices: string[]): void {
	const knownDevices: string[] = [];
	for (const device of devices) {
		if (attempt.subscribed.delete(device)) {
			knownDevices.push(device);
		}
	}

	if (attempt.isAuthorized && knownDevices.length > 0) {
		sendMessage(attempt, {type: "unsubscribe", devices: knownDevices});
	}
}

export {subscribeDevices, unsubscribeDevices};
