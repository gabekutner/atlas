import type {Message} from "@connection/messages.ts";
import type {Socket, SocketEvents} from "@connection/socket.ts";

type FakeSocket = {
	/** What the socket tells the SDK */
	events: SocketEvents;

	/** Every message the SDK sent, oldest first */
	sent: Message[];

	/** The code the SDK closed the socket with, if it has */
	closedWith: number | null;
};

type FakeServer = {
	/** Every socket the SDK opened, oldest first */
	sockets: FakeSocket[];
};

/**
 * Creates a fake server with no sockets yet
 */
function createFakeServer(): FakeServer {
	return {sockets: []};
}

/**
 * Opens a fake socket, for `transport` in the config
 */
function fakeTransport(server: FakeServer, _url: string, events: SocketEvents): Socket {
	const socket: FakeSocket = {events, sent: [], closedWith: null};
	server.sockets.push(socket);

	return {send: recordSent.bind(null, socket), close: recordClose.bind(null, socket)};
}

/**
 * Gets the socket opened last
 */
function getLatestSocket(server: FakeServer): FakeSocket {
	return server.sockets[server.sockets.length - 1];
}

/**
 * Records a message the SDK sent
 */
function recordSent(socket: FakeSocket, data: string): void {
	socket.sent.push(JSON.parse(data) as Message);
}

/**
 * Records the code the SDK closed the socket with
 */
function recordClose(socket: FakeSocket, code: number): void {
	socket.closedWith = code;
}

/**
 * Opens the socket from the server's side
 */
function open(socket: FakeSocket): void {
	socket.events.opened();
}

/**
 * Sends a message from the server
 */
function say(socket: FakeSocket, message: Message): void {
	socket.events.received(JSON.stringify(message));
}

/**
 * Closes the socket from the server's side with `code`
 */
function drop(socket: FakeSocket, code: number): void {
	socket.events.closed(code, "");
}

/**
 * Opens the socket and authorizes it for `lasting` milliseconds
 */
function accept(socket: FakeSocket, lasting = 60 * 60_000): void {
	open(socket);
	say(socket, {type: "authorized", expires: new Date(Date.now() + lasting).toISOString()});
}

/**
 * Sends an update placing a device standing still in Salt Lake City
 */
function report(socket: FakeSocket, device: string): void {
	const at = new Date().toISOString(), point = {latitude: 40.76, longitude: -111.89};
	say(socket, {type: "update", device, tracked: {now: {at, point, speed: 0}, matched: {at, position: point, jump: true}}});
}

/**
 * Gets the last message the SDK sent
 */
function getLastSent(socket: FakeSocket): Message {
	return socket.sent[socket.sent.length - 1];
}

export type {FakeServer, FakeSocket};
export {accept, createFakeServer, drop, fakeTransport, getLastSent, getLatestSocket, open, report, say};
