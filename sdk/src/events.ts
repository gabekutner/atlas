import type AuthorizationEvent from "@src/types/AuthorizationEvent.ts";
import type ConnectionState from "@src/types/ConnectionState.ts";
import type MarkerFrame from "@src/types/MarkerFrame.ts";
import type {ReactNativeAtlasSubscription} from "@src/types/ReactNativeAtlasAPI.ts";
import type Update from "@src/types/Update.ts";

type EventValues = {
	/** Where to draw a watched device, every frame */
	markerFrame: MarkerFrame;

	/** The connection's new state */
	connectionChange: ConnectionState;

	/** What happened when `fetchAuthorizationToken` was called */
	authorization: AuthorizationEvent;

	/** The devices the server still refuses */
	refused: string[];

	/** The device the server forgot */
	forgotten: string;

	/** What the server sent about a watched device */
	update: Update;
};

type EventName = keyof EventValues;

/** Called with the value its event passes */
type Listener<Name extends EventName> = (value: EventValues[Name]) => void;

/** The listeners for each event */
type Events = {[Name in EventName]: Set<Listener<Name>>};

/**
 * Creates events with no listeners
 */
function createEvents(): Events {
	return {markerFrame: new Set(), connectionChange: new Set(), authorization: new Set(), refused: new Set(), forgotten: new Set(), update: new Set()};
}

/**
 * Adds a listener for an event, and gets the subscription that removes it
 */
function addListener<Name extends EventName>(events: Events, name: Name, listener: Listener<Name>): ReactNativeAtlasSubscription {
	getListeners(events, name).add(listener);

	return {remove: removeListener.bind(null, events, name, listener)};
}

/**
 * Removes a listener for an event
 */
function removeListener(events: Events, name: EventName, listener: unknown): void {
	(events[name] as Set<unknown>).delete(listener);
}

/**
 * Removes every listener for every event
 */
function removeAllListeners(events: Events): void {
	for (const listeners of Object.values(events)) {
		listeners.clear();
	}
}

/**
 * Calls every listener for an event with its value
 */
function emitEvent<Name extends EventName>(events: Events, name: Name, value: EventValues[Name]): void {
	for (const listener of getListeners(events, name)) {
		listener(value);
	}
}

/**
 * Gets the listeners for an event
 */
function getListeners<Name extends EventName>(events: Events, name: Name): Set<Listener<Name>> {
	return events[name] as Set<Listener<Name>>;
}

export type {EventName, Events, EventValues, Listener};
export {addListener, createEvents, emitEvent, removeAllListeners, removeListener};
