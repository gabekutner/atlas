import CONST from "@src/CONST.ts";
import {clearTokenRenewal} from "./renewal.ts";
import type {Attempt} from "./types.ts";

/**
 * Restarts the wait for the next message. With nothing heard before it runs out,
 * the socket is taken as dead
 */
function listenForSilence(attempt: Attempt): void {
	if (attempt.silence !== null) {
		clearTimeout(attempt.silence);
	}

	attempt.silence = setTimeout(handleSilence.bind(null, attempt), CONST.CONNECTION.SILENCE_LIMIT_MS);
}

/**
 * Closes a socket that's gone quiet and tells the host, so it reconnects
 */
function handleSilence(attempt: Attempt): void {
	attempt.silence = null;
	attempt.socket?.close(CONST.CLOSE_CODE.SILENT, "heard nothing");
	finishAttempt(attempt, CONST.CLOSE_CODE.SILENT);
}

/**
 * Ends the attempt and tells the host, once, however many times the
 * socket reports closing
 */
function finishAttempt(attempt: Attempt, code: number): void {
	if (attempt.isEnded) {
		return;
	}

	clearTimers(attempt);
	attempt.isEnded = true;
	attempt.host.removeAttempt(attempt, code);
}

/**
 * Closes the socket for good, without telling the host
 */
function endAttempt(attempt: Attempt): void {
	clearTimers(attempt);
	attempt.isEnded = true;
	attempt.socket?.close(CONST.CLOSE_CODE.DONE, "done");
}

/**
 * Cancels the silence wait and the planned token renewal
 */
function clearTimers(attempt: Attempt): void {
	if (attempt.silence !== null) {
		clearTimeout(attempt.silence);
		attempt.silence = null;
	}

	clearTokenRenewal(attempt);
}

export {endAttempt, finishAttempt, listenForSilence};
