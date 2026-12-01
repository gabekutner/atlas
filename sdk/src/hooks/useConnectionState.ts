import {getConnectionState, subscribeConnectionState} from "@src/ReactNativeAtlas.ts";
import type ConnectionState from "@src/types/ConnectionState.ts";
import {useSyncExternalStore} from "react";

/**
 * Gets the connection's state, re-rendering whenever it changes
 */
function useConnectionState(): ConnectionState {
	return useSyncExternalStore(subscribeConnectionState, getConnectionState);
}

export default useConnectionState;
