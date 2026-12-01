import CONST from "@src/CONST.ts";

type Socket = {
	/** Sends a message to atlas-server */
	send: (data: string) => void;

	/** Closes the socket with a close code and a reason */
	close: (code: number, reason: string) => void;
};

type SocketEvents = {
	/** Called once the socket is open and ready to send */
	opened: () => void;

	/** Called with each message from atlas-server */
	received: (data: string) => void;

	/** Called when the socket closes, or fails and is treated as closed */
	closed: (code: number, reason: string) => void;
};

/** Opens a socket. The tests pass their own to stand in for atlas-server */
type Transport = (url: string, events: SocketEvents) => Socket;

/**
 * Opens a WebSocket to `url` and passes what happens on it to `events`
 */
function socketTransport(url: string, events: SocketEvents): Socket {
	const socket = new WebSocket(url);

	socket.onopen = events.opened;
	socket.onmessage = handleReceived.bind(null, events);
	socket.onclose = handleClosed.bind(null, events);
	socket.onerror = handleFailed.bind(null, events);

	return {send: socket.send.bind(socket), close: socket.close.bind(socket)};
}

/**
 * Passes a message from atlas-server on as text
 */
function handleReceived(events: SocketEvents, event: MessageEvent): void {
	events.received(String(event.data));
}

/**
 * Passes the close code and reason on
 */
function handleClosed(events: SocketEvents, event: CloseEvent): void {
	events.closed(event.code, event.reason);
}

/**
 * Treats a failed socket as closed because atlas-server couldn't be reached
 */
function handleFailed(events: SocketEvents): void {
	events.closed(CONST.CLOSE_CODE.UNREACHABLE, "failed");
}

export type {Socket, SocketEvents, Transport};
export default socketTransport;
