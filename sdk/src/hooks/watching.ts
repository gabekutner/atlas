import ReactNativeAtlas from "@src/ReactNativeAtlas.ts";

type Watching = {
	/** The devices this hook is watching */
	devices: Set<string>;
};

/**
 * Creates a hook's watching, with nothing watched yet
 */
function createWatching(): Watching {
	return {devices: new Set()};
}

/**
 * Watches the devices in `key`, one per line, and unwatches the ones no longer
 * in it
 */
function setWatchedDevices(watching: Watching, key: string): void {
	const next = new Set(key.split("\n").filter(Boolean));
	ReactNativeAtlas.watch([...next].filter(isMissingFrom.bind(null, watching.devices)));
	ReactNativeAtlas.unwatch([...watching.devices].filter(isMissingFrom.bind(null, next)));
	watching.devices = next;
}

/**
 * Gets the effect cleanup that unwatches everything this hook watched
 */
function getWatchingCleanup(watching: Watching): () => void {
	return removeWatchedDevices.bind(null, watching);
}

/**
 * Unwatches everything this hook watched
 */
function removeWatchedDevices(watching: Watching): void {
	ReactNativeAtlas.unwatch([...watching.devices]);
	watching.devices = new Set();
}

/**
 * Whether `device` is missing from `devices`
 */
function isMissingFrom(devices: Set<string>, device: string): boolean {
	return !devices.has(device);
}

export type {Watching};
export {createWatching, getWatchingCleanup, setWatchedDevices};
