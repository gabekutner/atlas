import CONST from "@src/CONST.ts";
import sendMessage from "./sendMessage.ts";
import type {Attempt} from "./types.ts";

/**
 * Renews the token on the same socket before it runs out at `expires`
 */
function planTokenRenewal(attempt: Attempt, expires: number): void {
	const timeLeft = expires - Date.now();
	clearTokenRenewal(attempt);
	if (Number.isNaN(timeLeft)) {
		return;
	}

	attempt.renewal = setTimeout(renewToken.bind(null, attempt), Math.max(0, timeLeft - Math.min(CONST.CONNECTION.RENEW_BEFORE_MS, timeLeft / 2)));
}

/**
 * Asks for a new token for the watched devices and sends it over the same socket
 */
function renewToken(attempt: Attempt): void {
	const devices = attempt.host.getWatchedDevices();
	attempt.renewal = null;
	attempt.host.fetchAuthorizationToken(devices)
		.then(handleTokenRenewed.bind(null, attempt, devices), handleRenewalFailed.bind(null, attempt, devices));
}

/**
 * Cancels the planned token renewal, if there is one
 */
function clearTokenRenewal(attempt: Attempt): void {
	if (attempt.renewal !== null) {
		clearTimeout(attempt.renewal);
		attempt.renewal = null;
	}
}

/**
 * Keeps the renewed token and authorizes the socket with it
 */
function handleTokenRenewed(attempt: Attempt, devices: string[], token: string): void {
	attempt.host.onAuthorization({success: true, devices});
	if (attempt.isEnded) {
		return;
	}

	attempt.host.setToken(token);
	sendMessage(attempt, {type: "authorize", token});
}

/**
 * Tries renewing again after a short wait
 */
function handleRenewalFailed(attempt: Attempt, devices: string[], error: unknown): void {
	attempt.host.onAuthorization({success: false, devices, error: error instanceof Error ? error.message : String(error)});
	if (attempt.isEnded) {
		return;
	}

	clearTokenRenewal(attempt);
	attempt.renewal = setTimeout(renewToken.bind(null, attempt), CONST.CONNECTION.RENEW_RETRY_MS);
}

export {clearTokenRenewal, planTokenRenewal, renewToken};
