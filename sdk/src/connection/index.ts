import CONST from "@src/CONST.ts";
import type AuthorizationEvent from "@src/types/AuthorizationEvent.ts";
import type ConnectionState from "@src/types/ConnectionState.ts";
import type {Attempt, AttemptHost} from "@connection/attempt/index.ts";
import {beginAttempt, createAttempt, endAttempt, subscribeDevices, unsubscribeDevices} from "@connection/attempt/index.ts";
import type {Message, Tracked} from "./messages.ts";
import type {Transport} from "./socket.ts";

type ConnectionOptions = {
	/** The address of atlas-server's watch WebSocket */
	url: string;

	/** Asks the app's backend for a token that allows the requested devices */
	fetchAuthorizationToken: (devices: string[]) => Promise<string>;

	/** Opens sockets */
	transport: Transport;

	/** Picks a share of each wait before reconnecting, so phones don't all reconnect at once */
	random: () => number;
};

type ConnectionEvents = {
	/** Called whenever the connection's state changes */
	onStateChange: (state: ConnectionState) => void;

	/** Called with each update for a watched device */
	onUpdate: (device: string, tracked: Tracked) => void;

	/** Called when the server forgets a device */
	onForgotten: (device: string) => void;

	/** Called with devices the server still refuses after a new token was asked for them */
	onRefused: (devices: string[]) => void;

	/** Called each time `fetchAuthorizationToken` gives a token or fails */
	onAuthorization: (event: AuthorizationEvent) => void;
};

type Connection = {
	/** How the connection reaches atlas-server */
	options: ConnectionOptions;

	/** What the connection tells whoever made it */
	events: ConnectionEvents;

	/** Each watched device, with how many times it's been watched */
	watched: Map<string, number>;

	/** The attempt opening or using a socket, if any */
	current: Attempt | null;

	/** Where the connection stands */
	state: ConnectionState;

	/** The last token, kept so a dropped socket can reconnect without asking for another */
	token: string | null;

	/** When the last token runs out, in milliseconds since 1970 */
	expires: number;

	/** Failures in a row, which set how long to wait before reconnecting */
	failures: number;

	/** The wait before reconnecting, if one is running */
	wait: ReturnType<typeof setTimeout> | null;
};

/**
 * Creates a connection that's disconnected until `startConnection`
 */
function createConnection(options: ConnectionOptions, events: ConnectionEvents): Connection {
	return {options, events, watched: new Map(), current: null, state: CONST.CONNECTION.STATE.DISCONNECTED, token: null, expires: 0, failures: 0, wait: null};
}

/**
 * Watches a device, subscribing to it if it's new. Each watch needs an unwatch
 * before the device is dropped
 */
function watchDevice(connection: Connection, device: string): void {
	const count = connection.watched.get(device) ?? 0;
	connection.watched.set(device, count + 1);
	if (count === 0 && connection.current) {
		subscribeDevices(connection.current, [device]);
	}
}

/**
 * Unwatches a device, unsubscribing from it once it's been unwatched as many
 * times as it was watched
 */
function unwatchDevice(connection: Connection, device: string): void {
	const count = connection.watched.get(device) ?? 0;
	if (count > 1) {
		connection.watched.set(device, count - 1);
		return;
	}

	connection.watched.delete(device);
	if (connection.current) {
		unsubscribeDevices(connection.current, [device]);
	}
}

/**
 * Gets the devices being watched
 */
function getWatchedDevices(connection: Connection): string[] {
	return [...connection.watched.keys()];
}

/**
 * Opens the first attempt, unless the connection is already started
 */
function startConnection(connection: Connection): void {
	if (connection.state !== CONST.CONNECTION.STATE.DISCONNECTED) {
		return;
	}

	setState(connection, CONST.CONNECTION.STATE.CONNECTING);
	openAttempt(connection);
}

/**
 * Closes the socket, forgets the token and stays closed until started again
 */
function stopConnection(connection: Connection): void {
	clearWait(connection);
	if (connection.current) {
		endAttempt(connection.current);
	}

	connection.current = null;
	connection.token = null;
	setState(connection, CONST.CONNECTION.STATE.DISCONNECTED);
}

/**
 * Reconnects now instead of waiting, such as when the network comes back
 */
function retryConnection(connection: Connection): void {
	if (connection.state !== CONST.CONNECTION.STATE.RECONNECTING) {
		return;
	}

	clearWait(connection);
	openAttempt(connection);
}

/**
 * Starts a new attempt with what it needs from the connection, read fresh so a
 * new `url` or `fetchAuthorizationToken` applies
 */
function openAttempt(connection: Connection): void {
	const {url, transport, fetchAuthorizationToken} = connection.options;
	const host: AttemptHost = {url, transport, fetchAuthorizationToken, getWatchedDevices: getWatchedDevices.bind(null, connection), getUsableToken: getUsableToken.bind(null, connection), setToken: setToken.bind(null, connection), setAuthorized: setAuthorized.bind(null, connection), removeAttempt: removeAttempt.bind(null, connection), onMessage: handleMessage.bind(null, connection), onRefused: connection.events.onRefused, onAuthorization: connection.events.onAuthorization};

	connection.current = createAttempt(host);
	beginAttempt(connection.current);
}

/**
 * Gets the kept token, unless it's about to run out
 */
function getUsableToken(connection: Connection): string | null {
	if (connection.token === null || connection.expires - Date.now() < CONST.CONNECTION.RENEW_BEFORE_MS) {
		return null;
	}

	return connection.token;
}

/**
 * Keeps a token for later attempts
 */
function setToken(connection: Connection, token: string): void {
	connection.token = token;
}

/**
 * Marks the connection connected with a token that runs out at `expires`
 */
function setAuthorized(connection: Connection, expires: number): void {
	connection.expires = expires;
	connection.failures = 0;
	setState(connection, CONST.CONNECTION.STATE.CONNECTED);
}

/**
 * Drops an attempt whose socket is gone and waits to reconnect, unless the
 * attempt was already replaced. A refused token is forgotten so the next
 * attempt asks for a new one
 */
function removeAttempt(connection: Connection, attempt: Attempt, code: number): void {
	if (connection.current !== attempt) {
		return;
	}

	connection.current = null;
	if (code === CONST.CLOSE_CODE.UNAUTHORIZED) {
		connection.token = null;
	}

	setState(connection, CONST.CONNECTION.STATE.RECONNECTING);
	connection.wait = setTimeout(reopenAttempt.bind(null, connection), getRetryDelay(connection, code));
}

/**
 * Passes updates and forgotten devices on to whoever made the connection
 */
function handleMessage(connection: Connection, message: Message): void {
	if (message.type === "update" && message.device && message.tracked) {
		connection.events.onUpdate(message.device, message.tracked);
	}

	if (message.type === "forgotten" && message.device) {
		connection.events.onForgotten(message.device);
	}
}

/**
 * Opens a new attempt once the wait before reconnecting is over
 */
function reopenAttempt(connection: Connection): void {
	connection.wait = null;
	openAttempt(connection);
}

/**
 * Gets how long to wait before reconnecting. It's under a second when the
 * server closed on purpose, and otherwise doubles after each failure in a row
 */
function getRetryDelay(connection: Connection, code: number): number {
	if (code === CONST.CLOSE_CODE.AWAY || code === CONST.CLOSE_CODE.BEHIND) {
		return connection.options.random() * CONST.CONNECTION.AWAY_RETRY_MS;
	}

	const longest = Math.min(CONST.CONNECTION.LONGEST_RETRY_MS, CONST.CONNECTION.FIRST_RETRY_MS * 2 ** connection.failures);
	connection.failures++;

	return connection.options.random() * longest;
}

/**
 * Changes the connection's state, telling whoever made it only when it differs
 */
function setState(connection: Connection, state: ConnectionState): void {
	if (connection.state === state) {
		return;
	}

	connection.state = state;
	connection.events.onStateChange(state);
}

/**
 * Cancels the wait before reconnecting, if one is running
 */
function clearWait(connection: Connection): void {
	if (connection.wait !== null) {
		clearTimeout(connection.wait);
		connection.wait = null;
	}
}

export type {Connection, ConnectionEvents, ConnectionOptions};
export {createConnection, getWatchedDevices, retryConnection, startConnection, stopConnection, unwatchDevice, watchDevice};
