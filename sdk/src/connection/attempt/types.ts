import type {Message} from "@connection/messages.ts";
import type {Socket, Transport} from "@connection/socket.ts";
import type AuthorizationEvent from "@src/types/AuthorizationEvent.ts";

type AttemptHost = {
	/** The address of atlas-server's watch WebSocket */
	url: string;

	/** Opens the socket */
	transport: Transport;

	/** Asks the app's backend for a token that allows the requested devices */
	fetchAuthorizationToken: (devices: string[]) => Promise<string>;

	/** Gets the devices being watched */
	getWatchedDevices: () => string[];

	/** Gets the token kept from an earlier attempt, unless it's about to run out */
	getUsableToken: () => string | null;

	/** Keeps a token for later attempts */
	setToken: (token: string) => void;

	/** Marks the connection authorized with a token that runs out at `expires` */
	setAuthorized: (expires: number) => void;

	/** Drops the attempt once its socket is gone, with the code it closed with, so the host can reconnect */
	removeAttempt: (attempt: Attempt, code: number) => void;

	/** Called with every message from the server */
	onMessage: (message: Message) => void;

	/** Called with devices the server still refuses after a new token was asked for them */
	onRefused: (devices: string[]) => void;

	/** Called each time `fetchAuthorizationToken` gives a token or fails */
	onAuthorization: (event: AuthorizationEvent) => void;
};

type Attempt = {
	/** The connection this attempt reports to */
	host: AttemptHost;

	/** The socket, once a token is in hand */
	socket: Socket | null;

	/** The token this socket authorizes with */
	token: string;

	/** The devices this socket has subscribed to */
	subscribed: Set<string>;

	/** Refused devices a new token has already been asked for, so each is only tried once */
	retried: Set<string>;

	/** Whether the server has accepted a token on this socket */
	isAuthorized: boolean;

	/** Whether this socket is done with, after which nothing it hears counts */
	isEnded: boolean;

	/** Closes the socket after hearing nothing for too long */
	silence: ReturnType<typeof setTimeout> | null;

	/** Renews the token before it runs out */
	renewal: ReturnType<typeof setTimeout> | null;
};

export type {Attempt, AttemptHost};
