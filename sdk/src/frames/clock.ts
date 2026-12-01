import CONST from "@src/CONST.ts";

type Gap = {
	/** When the update arrived, on the phone's clock, in milliseconds since 1970 */
	local: number;

	/** How far the phone's clock was ahead of the update's stamp, in milliseconds */
	gap: number;
};

type Clock = {
	/** The gaps seen over the last minute */
	gaps: Gap[];

	/** How far the phone's clock runs ahead of the server's, in milliseconds */
	difference: number;
};

/**
 * Creates a clock that takes the phone's and the server's clocks to agree until
 * it hears otherwise
 */
function createClock(): Clock {
	return {gaps: [], difference: 0};
}

/**
 * Adds an update stamped `stamped` that arrived at `local`, and gets that moment
 * on the server's clock. The smallest gap over the last minute is taken as the
 * difference between the clocks, since the quickest update was the least
 * delayed
 */
function addArrival(clock: Clock, stamped: number, local: number): number {
	clock.gaps = [...clock.gaps.filter(isWithin.bind(null, local - CONST.FRAMES.CLOCK_WINDOW_MS)), {local, gap: local - stamped}];
	clock.difference = Math.min(...clock.gaps.map(getGap));

	return getServerTime(clock, local);
}

/**
 * Gets a moment on the phone's clock as the same moment on the server's
 */
function getServerTime(clock: Clock, local: number): number {
	return local - clock.difference;
}

/**
 * Whether a gap was seen at or after `since`
 */
function isWithin(since: number, entry: Gap): boolean {
	return entry.local >= since;
}

/**
 * Gets the gap itself
 */
function getGap(entry: Gap): number {
	return entry.gap;
}

export type {Clock};
export {addArrival, createClock, getServerTime};
