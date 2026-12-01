/** Called with the network's new state */
type Listener = (state: {isConnected: boolean}) => void;

const listeners = new Set<Listener>();

/**
 * Calls `listener` whenever the test changes the state
 */
function addEventListener(listener: Listener): () => void {
	listeners.add(listener);
	return listeners.delete.bind(listeners, listener);
}

/**
 * Changes the state, calling every listener
 */
function change(isConnected: boolean): void {
	for (const listener of listeners) {
		listener({isConnected});
	}
}

export default {addEventListener, change};
