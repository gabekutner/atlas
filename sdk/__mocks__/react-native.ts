/** Called with the app's new state */
type Listener = (state: string) => void;

const listeners = new Set<Listener>();

/**
 * Calls `listener` whenever the test changes the state
 */
function addEventListener(_event: string, listener: Listener): {remove: () => void} {
	listeners.add(listener);
	return {remove: listeners.delete.bind(listeners, listener)};
}

/**
 * Changes the state, calling every listener
 */
function change(state: string): void {
	for (const listener of listeners) {
		listener(state);
	}
}

export const AppState = {addEventListener, change};
