import type {Message} from "@connection/messages.ts";
import type {Attempt} from "./types.ts";

/**
 * Sends a message over the attempt's socket, if it has one yet
 */
function sendMessage(attempt: Attempt, message: Message): void {
	attempt.socket?.send(JSON.stringify(message));
}

export default sendMessage;
