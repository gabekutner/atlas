import type {AppStateStatus, EventSubscription} from "react-native";
import {AppState} from "react-native";
import type {Connection} from "@connection/index.ts";
import {createConnection, getWatchedDevices, retryConnection, startConnection, stopConnection, unwatchDevice, watchDevice} from "@connection/index.ts";
import type {Tracked} from "@connection/messages.ts";
import socketTransport from "@connection/socket.ts";
import type {Frames} from "@frames/index.ts";
import {addTracked, createFrames, getFrames, removePlayback, resetPlayback, startPlayback, subscribeFrames} from "@frames/index.ts";
import type {NetInfoState, NetInfoSubscription} from "@react-native-community/netinfo";
import NetInfo from "@react-native-community/netinfo";
import CONST from "./CONST.ts";
import type {Events} from "./events.ts";
import {addListener, createEvents, emitEvent, removeAllListeners, removeListener} from "./events.ts";
import type AuthorizationEvent from "@src/types/AuthorizationEvent.ts";
import type ConnectionState from "@src/types/ConnectionState.ts";
import type MarkerFrame from "@src/types/MarkerFrame.ts";
import type ReactNativeAtlasAPI from "@src/types/ReactNativeAtlasAPI.ts";
import type {ReactNativeAtlasConfig, ReactNativeAtlasState, ReactNativeAtlasSubscription} from "@src/types/ReactNativeAtlasAPI.ts";
import type Update from "@src/types/Update.ts";

type Atlas = {
	/** Whether `ready` has been called */
	isReady: boolean;

	/** The connection to atlas-server */
	connection: Connection;

	/** One playback per watched device, and the frame loop */
	frames: Frames;

	/** The listeners added with the `on…` methods */
	events: Events;

	/** The listeners the hooks add, kept apart so `removeListeners` leaves them */
	hookEvents: Events;

	/** Stops the frame loop feeding `onMarkerFrame` listeners, while there are any */
	stopMarkerFrames: (() => void) | null;

	/** Reconnects when the app comes back to the foreground, while connected */
	appState: EventSubscription | null;

	/** Reconnects when the network comes back, while connected */
	network: NetInfoSubscription | null;
};

/**
 * Creates the atlas, not ready and disconnected
 */
function createAtlas(): Atlas {
	const events = createEvents(), hookEvents = createEvents(), frames = createFrames();
	const connection = createConnection({url: "", fetchAuthorizationToken: rejectNotReady, transport: socketTransport, random: Math.random}, {onStateChange: handleStateChange.bind(null, events, hookEvents), onUpdate: handleUpdate.bind(null, events, frames), onForgotten: handleForgotten.bind(null, events, frames), onRefused: handleRefused.bind(null, events), onAuthorization: handleAuthorization.bind(null, events)});

	return {isReady: false, connection, frames, events, hookEvents, stopMarkerFrames: null, appState: null, network: null};
}

/**
 * Takes the config. A new `url` or `fetchAuthorizationToken` is used from the
 * next connection
 */
function ready(atlas: Atlas, config: ReactNativeAtlasConfig): Promise<ReactNativeAtlasState> {
	atlas.connection.options.url = config.url;
	atlas.connection.options.fetchAuthorizationToken = config.authorization.fetchAuthorizationToken;
	atlas.connection.options.transport = config.transport ?? socketTransport;
	atlas.frames.minimumDelaySeconds = config.minimumDelaySeconds;
	atlas.isReady = true;

	return Promise.resolve(getState(atlas));
}

/**
 * Connects, and reconnects at once when the app comes back to the foreground or
 * the network comes back
 */
function connect(atlas: Atlas): void {
	if (!atlas.isReady) {
		throw new Error("call ReactNativeAtlas.ready before ReactNativeAtlas.connect");
	}

	if (atlas.connection.state !== CONST.CONNECTION.STATE.DISCONNECTED) {
		return;
	}

	startConnection(atlas.connection);
	atlas.appState = AppState.addEventListener("change", handleAppStateChange.bind(null, atlas));
	atlas.network = NetInfo.addEventListener(handleNetworkChange.bind(null, atlas));
}

/**
 * Disconnects and stops listening for the app and the network
 */
function disconnect(atlas: Atlas): void {
	atlas.appState?.remove();
	atlas.network?.();
	atlas.appState = null;
	atlas.network = null;
	stopConnection(atlas.connection);
}

/**
 * Watches devices, starting a playback for each one that's new
 */
function watch(atlas: Atlas, devices: string[]): void {
	for (const device of devices) {
		if (!atlas.connection.watched.has(device)) {
			startPlayback(atlas.frames, device);
		}

		watchDevice(atlas.connection, device);
	}
}

/**
 * Unwatches devices, removing the playback of each one that's no longer watched
 */
function unwatch(atlas: Atlas, devices: string[]): void {
	for (const device of devices) {
		unwatchDevice(atlas.connection, device);
		if (!atlas.connection.watched.has(device)) {
			removePlayback(atlas.frames, device);
		}
	}
}

/**
 * Gets where the SDK stands
 */
function getState(atlas: Atlas): ReactNativeAtlasState {
	return {isReady: atlas.isReady, connection: atlas.connection.state, watchedDevices: getWatchedDevices(atlas.connection)};
}

/**
 * Adds a marker frame listener, starting the frame loop for the first one
 */
function onMarkerFrame(atlas: Atlas, listener: (frame: MarkerFrame) => void): ReactNativeAtlasSubscription {
	addListener(atlas.events, "markerFrame", listener);
	if (!atlas.stopMarkerFrames) {
		atlas.stopMarkerFrames = subscribeFrames(atlas.frames, emitMarkerFrames.bind(null, atlas));
	}

	return {remove: removeMarkerFrameListener.bind(null, atlas, listener)};
}

/**
 * Adds a connection state listener
 */
function onConnectionChange(atlas: Atlas, listener: (state: ConnectionState) => void): ReactNativeAtlasSubscription {
	return addListener(atlas.events, "connectionChange", listener);
}

/**
 * Adds an authorization listener
 */
function onAuthorization(atlas: Atlas, listener: (event: AuthorizationEvent) => void): ReactNativeAtlasSubscription {
	return addListener(atlas.events, "authorization", listener);
}

/**
 * Adds a refused devices listener
 */
function onRefused(atlas: Atlas, listener: (devices: string[]) => void): ReactNativeAtlasSubscription {
	return addListener(atlas.events, "refused", listener);
}

/**
 * Adds a forgotten device listener
 */
function onForgotten(atlas: Atlas, listener: (device: string) => void): ReactNativeAtlasSubscription {
	return addListener(atlas.events, "forgotten", listener);
}

/**
 * Adds an update listener
 */
function onUpdate(atlas: Atlas, listener: (update: Update) => void): ReactNativeAtlasSubscription {
	return addListener(atlas.events, "update", listener);
}

/**
 * Removes every listener and stops the frame loop feeding them
 */
function removeListeners(atlas: Atlas): void {
	removeAllListeners(atlas.events);
	atlas.stopMarkerFrames?.();
	atlas.stopMarkerFrames = null;
}

/**
 * Removes a marker frame listener, stopping the frame loop after the last one
 */
function removeMarkerFrameListener(atlas: Atlas, listener: (frame: MarkerFrame) => void): void {
	removeListener(atlas.events, "markerFrame", listener);
	if (atlas.events.markerFrame.size === 0) {
		atlas.stopMarkerFrames?.();
		atlas.stopMarkerFrames = null;
	}
}

/**
 * Passes every device the last frame drew to the marker frame listeners
 */
function emitMarkerFrames(atlas: Atlas): void {
	for (const frame of getFrames(atlas.frames).values()) {
		emitEvent(atlas.events, "markerFrame", frame);
	}
}

/**
 * Passes the connection's new state to its listeners and the hooks
 */
function handleStateChange(events: Events, hookEvents: Events, state: ConnectionState): void {
	emitEvent(events, "connectionChange", state);
	emitEvent(hookEvents, "connectionChange", state);
}

/**
 * Passes an update to the device's playback and to the update listeners
 */
function handleUpdate(events: Events, frames: Frames, device: string, tracked: Tracked): void {
	addTracked(frames, device, tracked);
	emitEvent(events, "update", {device, tracked});
}

/**
 * Starts a forgotten device's playback over and tells the listeners
 */
function handleForgotten(events: Events, frames: Frames, device: string): void {
	resetPlayback(frames, device);
	emitEvent(events, "forgotten", device);
}

/**
 * Passes refused devices to their listeners
 */
function handleRefused(events: Events, devices: string[]): void {
	emitEvent(events, "refused", devices);
}

/**
 * Passes what happened to `fetchAuthorizationToken` to its listeners
 */
function handleAuthorization(events: Events, event: AuthorizationEvent): void {
	emitEvent(events, "authorization", event);
}

/**
 * Reconnects at once when the app comes back to the foreground
 */
function handleAppStateChange(atlas: Atlas, state: AppStateStatus): void {
	if (state === "active") {
		retryConnection(atlas.connection);
	}
}

/**
 * Reconnects at once when the network comes back
 */
function handleNetworkChange(atlas: Atlas, state: NetInfoState): void {
	if (state.isConnected) {
		retryConnection(atlas.connection);
	}
}

/**
 * Stands in for `fetchAuthorizationToken` until `ready` gives the real one
 */
function rejectNotReady(): Promise<string> {
	return Promise.reject(new Error("call ReactNativeAtlas.ready first"));
}

/**
 * Subscribes the hooks to every frame
 */
function subscribeMarkerFrames(listener: () => void): () => void {
	return subscribeFrames(atlas.frames, listener);
}

/**
 * Gets what the last frame drew, for the hooks
 */
function getMarkerFrames(): ReadonlyMap<string, MarkerFrame> {
	return getFrames(atlas.frames);
}

/**
 * Subscribes the hooks to the connection's state
 */
function subscribeConnectionState(listener: () => void): () => void {
	return addListener(atlas.hookEvents, "connectionChange", listener).remove;
}

/**
 * Gets the connection's state, for the hooks
 */
function getConnectionState(): ConnectionState {
	return atlas.connection.state;
}

/** The one atlas the app uses */
const atlas = createAtlas();

/** The SDK. See `ReactNativeAtlasAPI` for what each method does */
const ReactNativeAtlas: ReactNativeAtlasAPI = {
	ready: ready.bind(null, atlas),
	connect: connect.bind(null, atlas),
	disconnect: disconnect.bind(null, atlas),
	watch: watch.bind(null, atlas),
	unwatch: unwatch.bind(null, atlas),
	getState: getState.bind(null, atlas),
	onMarkerFrame: onMarkerFrame.bind(null, atlas),
	onConnectionChange: onConnectionChange.bind(null, atlas),
	onAuthorization: onAuthorization.bind(null, atlas),
	onRefused: onRefused.bind(null, atlas),
	onForgotten: onForgotten.bind(null, atlas),
	onUpdate: onUpdate.bind(null, atlas),
	removeListeners: removeListeners.bind(null, atlas)
};

export {getConnectionState, getMarkerFrames, subscribeConnectionState, subscribeMarkerFrames};
export default ReactNativeAtlas;
