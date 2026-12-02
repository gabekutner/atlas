// @vitest-environment jsdom
import NetInfo from "@react-native-community/netinfo";
import {act, cleanup, renderHook} from "@testing-library/react";
import {AppState} from "react-native";
import {afterEach, beforeEach, describe, expect, it, vi} from "vitest";
import ReactNativeAtlas, {useConnectionState, useMarker, useMarkers} from "@src/index.ts";
import type AuthorizationEvent from "@src/types/AuthorizationEvent.ts";
import type ConnectionState from "@src/types/ConnectionState.ts";
import type MarkerFrame from "@src/types/MarkerFrame.ts";
import type Update from "@src/types/Update.ts";
import type {FakeServer, FakeSocket} from "./fakeServer.ts";
import {accept, createFakeServer, drop, fakeTransport, getLatestSocket, report} from "./fakeServer.ts";

vi.mock("react-native");
vi.mock("@react-native-community/netinfo");

type Changing<T> = {
	/** Changes the mocked state, calling every listener */
	change: (value: T) => void;
};

const appState = AppState as unknown as Changing<string>;
const network = NetInfo as unknown as Changing<boolean>;

let server: FakeServer;

/**
 * Gives the same token every time
 */
function fetchAuthorizationToken(): Promise<string> {
	return Promise.resolve("token");
}

/**
 * Draws the car
 */
function useCarMarker(): MarkerFrame | null {
	return useMarker("car");
}

/**
 * Draws the car and the bike
 */
function useCarAndBikeMarkers(): ReadonlyMap<string, MarkerFrame> {
	return useMarkers(["car", "bike"]);
}

/**
 * Draws the given devices
 */
function useMarkersOf(devices: string[]): ReadonlyMap<string, MarkerFrame> {
	return useMarkers(devices);
}

/**
 * Adds a value to a list
 */
function addTo<T>(list: T[], value: T): void {
	list.push(value);
}

/**
 * Lets `ms` milliseconds pass
 */
async function advanceTimers(ms: number): Promise<void> {
	await vi.advanceTimersByTimeAsync(ms);
}

/**
 * Lets `ms` milliseconds pass, letting React render what changed
 */
async function passTime(ms: number): Promise<void> {
	await act(advanceTimers.bind(null, ms));
}

/**
 * Accepts the socket opened last
 */
function acceptLatestSocket(): void {
	accept(getLatestSocket(server));
}

/**
 * Connects and accepts the first socket
 */
async function connect(): Promise<FakeSocket> {
	ReactNativeAtlas.connect();
	await passTime(0);
	act(acceptLatestSocket);

	return getLatestSocket(server);
}

/**
 * Gets the SDK ready against a fresh fake server, with fake timers and the
 * longest wait before reconnecting
 */
async function setUp(): Promise<void> {
	vi.useFakeTimers();
	vi.spyOn(Math, "random").mockReturnValue(1);
	server = createFakeServer();
	await ReactNativeAtlas.ready({url: "ws://atlas/subscribe", authorization: {fetchAuthorizationToken}, minimumDelaySeconds: 1, transport: fakeTransport.bind(null, server)});
}

/**
 * Unmounts the hooks, disconnects, removes the listeners, and lets the frame
 * loop wind down, so the next test starts clean
 */
function tearDown(): void {
	cleanup();
	ReactNativeAtlas.disconnect();
	ReactNativeAtlas.removeListeners();
	vi.advanceTimersByTime(100);
	vi.useRealTimers();
	vi.restoreAllMocks();
}

beforeEach(setUp);
afterEach(tearDown);

describe("ReactNativeAtlas", () => {
	it("says where it stands", async () => {
		expect(await ReactNativeAtlas.ready({url: "ws://atlas/subscribe", authorization: {fetchAuthorizationToken}, transport: fakeTransport.bind(null, server)})).toEqual({isReady: true, connection: "disconnected", watchedDevices: []});

		ReactNativeAtlas.watch(["car"]);
		await connect();

		expect(ReactNativeAtlas.getState()).toEqual({isReady: true, connection: "connected", watchedDevices: ["car"]});
		ReactNativeAtlas.unwatch(["car"]);
	});

	it("tells its listeners how the connection and authorization go", async () => {
		const states: ConnectionState[] = [], authorizations: AuthorizationEvent[] = [];
		ReactNativeAtlas.onConnectionChange(addTo.bind(null, states));
		ReactNativeAtlas.onAuthorization(addTo.bind(null, authorizations));

		await connect();

		expect(states).toEqual(["connecting", "connected"]);
		expect(authorizations).toEqual([{success: true, devices: []}]);
	});

	it("keeps a device watched until it's unwatched as many times as it was watched", async () => {
		ReactNativeAtlas.watch(["car"]);
		ReactNativeAtlas.watch(["car"]);
		ReactNativeAtlas.unwatch(["car"]);
		expect(ReactNativeAtlas.getState().watchedDevices).toEqual(["car"]);

		ReactNativeAtlas.unwatch(["car"]);
		expect(ReactNativeAtlas.getState().watchedDevices).toEqual([]);
	});

	it("passes each watched device's marker to its listeners every frame, once it's been seen", async () => {
		const frames: MarkerFrame[] = [];
		const subscription = ReactNativeAtlas.onMarkerFrame(addTo.bind(null, frames));
		ReactNativeAtlas.watch(["car"]);
		const socket = await connect();

		report(socket, "car");
		await passTime(2_000);
		expect(frames.length).toBeGreaterThan(10);
		expect(frames[frames.length - 1].device).toBe("car");
		expect(frames[frames.length - 1].position.latitude).toBeCloseTo(40.76, 5);

		subscription.remove();
		const count = frames.length;
		await passTime(1_000);
		expect(frames).toHaveLength(count);
		ReactNativeAtlas.unwatch(["car"]);
	});

	it("passes each update the server sends to its listeners as it arrives", async () => {
		const updates: Update[] = [];
		ReactNativeAtlas.onUpdate(addTo.bind(null, updates));
		ReactNativeAtlas.watch(["car"]);
		const socket = await connect();

		report(socket, "car");

		expect(updates).toHaveLength(1);
		expect(updates[0].device).toBe("car");
		expect(updates[0].tracked.matched?.position).toEqual({latitude: 40.76, longitude: -111.89});
		ReactNativeAtlas.unwatch(["car"]);
	});

	it("stops calling listeners once they're removed", async () => {
		const states: ConnectionState[] = [];
		ReactNativeAtlas.onConnectionChange(addTo.bind(null, states));
		ReactNativeAtlas.removeListeners();

		await connect();

		expect(states).toEqual([]);
	});

	it("reconnects at once when the app comes back to the foreground", async () => {
		await connect();
		drop(getLatestSocket(server), 1006);

		await act(async () => {
			appState.change("active");
		});
		await passTime(0);

		expect(server.sockets).toHaveLength(2);
	});

	it("reconnects at once when the network comes back", async () => {
		await connect();
		drop(getLatestSocket(server), 1006);

		await act(async () => {
			network.change(true);
		});
		await passTime(0);

		expect(server.sockets).toHaveLength(2);
	});
});

describe("the hooks", () => {
	it("follow the state of the connection", async () => {
		const {result} = renderHook(useConnectionState);
		expect(result.current).toBe("disconnected");

		await connect();

		expect(result.current).toBe("connected");
	});

	it("keep following the state of the connection after the app removes its listeners", async () => {
		const {result} = renderHook(useConnectionState);
		ReactNativeAtlas.removeListeners();

		await connect();

		expect(result.current).toBe("connected");
	});

	it("watch a device and draw its marker once it's been seen", async () => {
		const {result} = renderHook(useCarMarker);
		const socket = await connect();
		expect(socket.sent).toContainEqual({type: "subscribe", devices: ["car"]});
		expect(result.current).toBeNull();

		await act(async () => {
			report(socket, "car");
		});
		await passTime(2_000);

		expect(result.current?.position.latitude).toBeCloseTo(40.76, 5);
	});

	it("stop watching a device once it's no longer asked for", async () => {
		const {rerender} = renderHook(useMarkersOf, {initialProps: ["car", "bike"]});
		const socket = await connect();

		rerender(["bike"]);

		expect(socket.sent).toContainEqual({type: "unsubscribe", devices: ["car"]});
		expect(socket.sent).not.toContainEqual({type: "unsubscribe", devices: ["bike"]});
	});

	it("draw several devices over the one connection", async () => {
		const {result} = renderHook(useCarAndBikeMarkers);
		const socket = await connect();

		await act(async () => {
			report(socket, "car");
			report(socket, "bike");
		});
		await passTime(2_000);

		expect([...result.current.keys()].sort()).toEqual(["bike", "car"]);
		expect(server.sockets).toHaveLength(1);
	});

	it("watch once under React's strict mode, which runs everything twice", async () => {
		const {result} = renderHook(useCarMarker, {reactStrictMode: true});
		const socket = await connect();

		await act(async () => {
			report(socket, "car");
		});
		await passTime(2_000);

		expect(server.sockets).toHaveLength(1);
		expect(socket.sent).toContainEqual({type: "subscribe", devices: ["car"]});
		expect(result.current).not.toBeNull();
	});

	it("stop watching once unmounted", async () => {
		const {unmount} = renderHook(useCarMarker);
		await connect();

		unmount();

		expect(ReactNativeAtlas.getState().watchedDevices).toEqual([]);
	});
});
