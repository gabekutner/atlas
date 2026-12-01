import type MarkerFrame from "@src/types/MarkerFrame.ts";
import useMarkers from "./useMarkers.ts";

/**
 * Watches a device while the component is mounted, and gets where to draw it,
 * or null until it's been seen
 */
function useMarker(device: string): MarkerFrame | null {
	return useMarkers([device]).get(device) ?? null;
}

export default useMarker;
