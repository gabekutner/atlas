import {afterEach, beforeEach, describe, expect, it, vi} from "vitest";
import type {Connection} from "@connection/index.ts";
import {createConnection, retryConnection, startConnection, stopConnection, unwatchDevice, watchDevice} from "@connection/index.ts";
import type {Tracked} from "@connection/messages.ts";
import type AuthorizationEvent from "@src/types/AuthorizationEvent.ts";
import type ConnectionState from "@src/types/ConnectionState.ts";
import type {FakeServer, FakeSocket} from "./fakeServer.ts";
import {accept, createFakeServer, drop, fakeTransport, getLastSent, getLatestSocket, open, say} from "./fakeServer.ts";

type Records = {
	/** The devices each token was asked for */
	asked: string[][];

	/** Every state the connection changed to */
	states: ConnectionState[];

	/** Every update, as its device and time */
	updates: string[];

	/** Every list of refused devices */
	refusals: string[][];

	/** What happened each time a token was asked for */
	authorizations: AuthorizationEvent[];

	/** Whether the backend fails to give tokens */
	isFailing: boolean;
};

type World = {
	/** The fake atlas-server */
	server: FakeServer;

	/** What the connection reported */
	records: Records;

	/** The connection under test */
	connection: Connection;
};

/**
 * Creates a connection to a fake server, recording everything it reports
 */
function createWorld(): World {
	const server = createFakeServer(), records: Records = {asked: [], states: [], updates: [], refusals: [], authorizations: [], isFailing: false};
	const connection = createConnection({url: "ws://atlas/subscribe", fetchAuthorizationToken: fetchAuthorizationToken.bind(null, records), transport: fakeTransport.bind(null, server), random: getOne}, {onStateChange: recordState.bind(null, records), onUpdate: recordUpdate.bind(null, records), onForgotten: ignoreEvent, onRefused: recordRefusal.bind(null, records), onAuthorization: recordAuthorization.bind(null, records)});

	return {server, records, connection};
}

/**
 * Gives a numbered token for the devices, or fails while the backend is down
 */
function fetchAuthorizationToken(records: Records, devices: string[]): Promise<string> {
	records.asked.push(devices);
	if (records.isFailing) {
		return Promise.reject(new Error("the backend is down"));
	}

	return Promise.resolve(`token-${records.asked.length}`);
}

/**
 * Records a state change
 */
function recordState(records: Records, state: ConnectionState): void {
	records.states.push(state);
}

/**
 * Records an update as its device and time
 */
function recordUpdate(records: Records, device: string, tracked: Tracked): void {
	records.updates.push(`${device} ${tracked.now.at}`);
}

/**
 * Records refused devices
 */
function recordRefusal(records: Records, devices: string[]): void {
	records.refusals.push(devices);
}

/**
 * Records what happened when a token was asked for
 */
function recordAuthorization(records: Records, event: AuthorizationEvent): void {
	records.authorizations.push(event);
}

/**
 * Ignores an event the test doesn't check
 */
function ignoreEvent(): void {}

/**
 * Stands in for `Math.random`, so every wait before reconnecting is the longest
 * it can be
 */
function getOne(): number {
	return 1;
}

/**
 * Watches the devices, connects, and accepts the first socket
 */
async function connect(world: World, ...devices: string[]): Promise<FakeSocket> {
	for (const device of devices) {
		watchDevice(world.connection, device);
	}

	startConnection(world.connection);
	await flushTimers();
	accept(getLatestSocket(world.server));

	return getLatestSocket(world.server);
}

/**
 * Lets time pass with the server sending a heartbeat every 10 seconds
 */
async function passTimeWithHeartbeats(world: World, ms: number): Promise<void> {
	for (let passed = 0; passed < ms; passed += 10_000) {
		await passTime(Math.min(10_000, ms - passed));
		say(getLatestSocket(world.server), {type: "heartbeat"});
	}
}

/**
 * Waits until another socket has been opened
 */
async function waitForNewSocket(world: World): Promise<void> {
	const count = world.server.sockets.length;
	while (world.server.sockets.length === count) {
		await passTime(100);
	}
}

/**
 * Runs whatever is due now, including settled promises
 */
async function flushTimers(): Promise<void> {
	await vi.advanceTimersByTimeAsync(0);
}

/**
 * Lets `ms` milliseconds pass
 */
async function passTime(ms: number): Promise<void> {
	await vi.advanceTimersByTimeAsync(ms);
}

beforeEach(vi.useFakeTimers);
afterEach(vi.useRealTimers);

describe("the connection", () => {
	it("authorizes with a token for the watched devices and subscribes once authorized", async () => {
		const world = createWorld();
		const socket = await connect(world, "car");

		expect(world.records.asked).toEqual([["car"]]);
		expect(socket.sent).toEqual([{type: "authorize", token: "token-1"}, {type: "subscribe", devices: ["car"]}]);
		expect(world.records.states).toEqual(["connecting", "connected"]);
		expect(world.records.authorizations).toEqual([{success: true, devices: ["car"]}]);
	});

	it("passes updates on", async () => {
		const world = createWorld();
		const socket = await connect(world, "car");

		say(socket, {type: "update", device: "car", tracked: {now: {at: "then", point: {latitude: 1, longitude: 2}}}});

		expect(world.records.updates).toEqual(["car then"]);
	});

	it("reconnects after hearing nothing for too long", async () => {
		const world = createWorld();
		const socket = await connect(world, "car");

		await passTime(24_000);
		say(socket, {type: "heartbeat"});
		await passTime(24_000);
		expect(world.server.sockets).toHaveLength(1);

		await passTime(1_000);
		expect(socket.closedWith).toBe(4000);
		expect(world.connection.state).toBe("reconnecting");

		await passTime(500);
		expect(world.server.sockets).toHaveLength(2);
	});

	it("waits longer after each failure", async () => {
		const world = createWorld();
		startConnection(world.connection);
		await flushTimers();

		for (const wait of [500, 1_000, 2_000, 4_000]) {
			const count = world.server.sockets.length;
			drop(getLatestSocket(world.server), 1006);
			await passTime(wait - 1);
			expect(world.server.sockets).toHaveLength(count);
			await passTime(1);
			expect(world.server.sockets).toHaveLength(count + 1);
		}
	});

	it("waits no longer than thirty seconds", async () => {
		const world = createWorld();
		startConnection(world.connection);
		await flushTimers();

		for (let i = 0; i < 8; i++) {
			drop(getLatestSocket(world.server), 1006);
			await waitForNewSocket(world);
		}

		drop(getLatestSocket(world.server), 1006);
		await passTime(29_999);
		expect(world.server.sockets).toHaveLength(9);
		await passTime(1);
		expect(world.server.sockets).toHaveLength(10);
	});

	it("reconnects almost at once when the server sends it away", async () => {
		const world = createWorld();
		const socket = await connect(world, "car");

		drop(socket, 1001);
		await passTime(1_000);

		expect(world.server.sockets).toHaveLength(2);
	});

	it("keeps its token for a dropped connection but brings a new one once it's refused", async () => {
		const world = createWorld();
		await connect(world, "car");

		drop(getLatestSocket(world.server), 1006);
		await passTime(500);
		accept(getLatestSocket(world.server));
		expect(world.records.asked).toHaveLength(1);
		expect(getLatestSocket(world.server).sent[0]).toEqual({type: "authorize", token: "token-1"});

		drop(getLatestSocket(world.server), 4001);
		await passTime(500);
		expect(world.records.asked).toHaveLength(2);
		open(getLatestSocket(world.server));
		expect(getLatestSocket(world.server).sent[0]).toEqual({type: "authorize", token: "token-2"});
	});

	it("subscribes to every watched device again after reconnecting", async () => {
		const world = createWorld();
		await connect(world, "car", "bike");

		drop(getLatestSocket(world.server), 1001);
		await passTime(1_000);
		accept(getLatestSocket(world.server));

		expect(getLastSent(getLatestSocket(world.server))).toEqual({type: "subscribe", devices: ["car", "bike"]});
	});

	it("renews its token on the same connection before it runs out", async () => {
		const world = createWorld();
		watchDevice(world.connection, "car");
		startConnection(world.connection);
		await flushTimers();
		accept(getLatestSocket(world.server), 10 * 60_000);

		await passTimeWithHeartbeats(world, 9 * 60_000);

		expect(world.records.asked).toHaveLength(2);
		expect(world.server.sockets).toHaveLength(1);
		expect(getLastSent(getLatestSocket(world.server))).toEqual({type: "authorize", token: "token-2"});
	});

	it("asks once more for a token when devices are refused, then reports them", async () => {
		const world = createWorld();
		const socket = await connect(world, "car");

		watchDevice(world.connection, "bike");
		expect(getLastSent(socket)).toEqual({type: "subscribe", devices: ["bike"]});

        say(socket, {type: "error", code: "devices_not_allowed", message: "not allowed", devices: ["bike"]});
		await flushTimers();
		expect(world.records.asked[1]).toEqual(["car", "bike"]);
		expect(getLastSent(socket)).toEqual({type: "authorize", token: "token-2"});

		say(socket, {type: "authorized", expires: new Date(Date.now() + 60 * 60_000).toISOString()});
		expect(getLastSent(socket)).toEqual({type: "subscribe", devices: ["bike"]});

        say(socket, {type: "error", code: "devices_not_allowed", message: "not allowed", devices: ["bike"]});
		expect(world.records.refusals).toEqual([["bike"]]);
	});

	it("keeps a device watched until it's unwatched as many times as it was watched", async () => {
		const world = createWorld();
		const socket = await connect(world, "car");

		watchDevice(world.connection, "car");
		unwatchDevice(world.connection, "car");
		expect(socket.sent).toHaveLength(2);

		unwatchDevice(world.connection, "car");
		expect(getLastSent(socket)).toEqual({type: "unsubscribe", devices: ["car"]});
	});

	it("tries again after a wait when the backend can't give it a token, and says why", async () => {
		const world = createWorld();
		world.records.isFailing = true;
		startConnection(world.connection);
		await flushTimers();
		expect(world.connection.state).toBe("reconnecting");
		expect(world.records.authorizations).toEqual([{success: false, devices: [], error: "the backend is down"}]);

		world.records.isFailing = false;
		await passTime(500);
		expect(world.server.sockets).toHaveLength(1);
	});

	it("skips the wait when told to retry", async () => {
		const world = createWorld();
		startConnection(world.connection);
		await flushTimers();

		drop(getLatestSocket(world.server), 1006);
		retryConnection(world.connection);
		await flushTimers();

		expect(world.server.sockets).toHaveLength(2);
	});

	it("closes its connection and stays closed once stopped", async () => {
		const world = createWorld();
		const socket = await connect(world, "car");

		stopConnection(world.connection);
		drop(socket, 1000);
		await passTime(60_000);

		expect(socket.closedWith).toBe(1000);
		expect(world.server.sockets).toHaveLength(1);
		expect(world.connection.state).toBe("disconnected");
	});
});
