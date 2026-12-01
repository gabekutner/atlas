import {useEffect, useMemo, useState, useSyncExternalStore} from "react";
import {getMarkerFrames, subscribeMarkerFrames} from "@src/ReactNativeAtlas.ts";
import type MarkerFrame from "@src/types/MarkerFrame.ts";
import {createWatching, getWatchingCleanup, setWatchedDevices} from "./watching.ts";

/**
 * Watches devices while the component is mounted, and gets where to draw each
 * one that's been seen, re-rendering every frame
 */
function useMarkers(devices: string[]): ReadonlyMap<string, MarkerFrame> {
	const [watching] = useState(createWatching);
	const drawn = useSyncExternalStore(subscribeMarkerFrames, getMarkerFrames);
	const key = devices.join("\n");

	useEffect(setWatchedDevices.bind(null, watching, key), [watching, key]);
	useEffect(getWatchingCleanup.bind(null, watching), [watching]);

	return useMemo(getPickedFrames.bind(null, drawn, key), [drawn, key]);
}

/**
 * Gets the drawn frames of just the devices in `key`, one per line
 */
function getPickedFrames(drawn: ReadonlyMap<string, MarkerFrame>, key: string): ReadonlyMap<string, MarkerFrame> {
	const picked = new Map<string, MarkerFrame>();
	for (const device of key.split("\n")) {
		const frame = drawn.get(device);
		if (frame) {
			picked.set(device, frame);
		}
	}

	return picked;
}

export default useMarkers;
