import type {Transport} from "@connection/socket.ts";
import type Authorization from "./Authorization.ts";
import type AuthorizationEvent from "./AuthorizationEvent.ts";
import type ConnectionState from "./ConnectionState.ts";
import type MarkerFrame from "./MarkerFrame.ts";
import type Update from "./Update.ts";

type ReactNativeAtlasConfig = {
	/** The address of atlas-server's watch WebSocket */
	url: string;

	/** How the SDK gets its authorization tokens */
	authorization: Authorization;

	/**
     * The shortest time markers are drawn behind live, in seconds. Drawing a little
     * behind leaves time for the next update to arrive, so markers glide
     * smoothly instead of stopping and starting. Defaults to 4. The SDK draws
     * further behind when updates arrive late
     */
	minimumDelaySeconds?: number;

	/** @internal Opens sockets. The tests replace this */
	transport?: Transport;
};

type ReactNativeAtlasState = {
	/** Whether the `ready` function has been called */
	isReady: boolean;

	/** Where the connection to atlas-server stands */
	connection: ConnectionState;

	/** The list of devices being watched */
	watchedDevices: string[];
};

type ReactNativeAtlasSubscription = {
	/** Removes the listener */
	remove: () => void;
};

/**
 * Everything the SDK can do. Add listeners with the `on…` methods, call
 * `ready` once when the app launches, then `connect`, and `watch` the devices to draw
 */
type ReactNativeAtlasAPI = {
	/**
     * Sets up the SDK. Call it once when the app launches, before `connect`.
     * Calling it again replaces the config, and a new `url` is used from the
     * next connection
     */
	ready: (config: ReactNativeAtlasConfig) => Promise<ReactNativeAtlasState>;

	/**
     * Connects to atlas-server and stays connected until `disconnect`. Reconnects
     * whenever the connection drops, and at once when the app comes back to the
     * foreground or the network comes back. Throws if `ready` hasn't been called
     */
	connect: () => void;

	/** Disconnects and stays disconnected until `connect` */
	disconnect: () => void;

	/**
     * Watches devices, so they're drawn once they've been seen. A device watched
     * more than once stays watched until it's unwatched as many times
     */
	watch: (devices: string[]) => void;

	/** Stops watching devices. A device that's no longer watched stops being drawn immediately */
	unwatch: (devices: string[]) => void;

	/** Gets the state of the SDK */
	getState: () => ReactNativeAtlasState;

	/** Calls `listener` every frame with where to draw each watched device that's been seen */
	onMarkerFrame: (listener: (frame: MarkerFrame) => void) => ReactNativeAtlasSubscription;

	/** Calls `listener` whenever the connection's state changes */
	onConnectionChange: (listener: (state: ConnectionState) => void) => ReactNativeAtlasSubscription;

	/** Calls `listener` each time `fetchAuthorizationToken` gives a token or fails */
	onAuthorization: (listener: (event: AuthorizationEvent) => void) => ReactNativeAtlasSubscription;

	/** Calls `listener` with devices the server still refuses after a new token was asked for them */
	onRefused: (listener: (devices: string[]) => void) => ReactNativeAtlasSubscription;

	/**
     * Calls `listener` when the server forgets a device, such as after not
     * hearing from it for ten minutes. It stops being drawn until it's heard from again
     */
	onForgotten: (listener: (device: string) => void) => ReactNativeAtlasSubscription;

	/**
     * Calls `listener` with each update the server sends for a watched device, as it
     * arrives. The marker is drawn from these a few seconds later
     */
	onUpdate: (listener: (update: Update) => void) => ReactNativeAtlasSubscription;

	/** Removes every listener added with the `on…` methods */
	removeListeners: () => void;
};

export default ReactNativeAtlasAPI;
export type {ReactNativeAtlasConfig, ReactNativeAtlasState, ReactNativeAtlasSubscription};
