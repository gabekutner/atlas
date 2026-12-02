import {useCallback, useEffect, useState} from "react";
import {fetchState, fetchTrip, fetchTrips, startTrip, stopTrip} from "@libs/Backend";
import type BackendState from "@src/types/BackendState";
import type PlayingTrip from "@src/types/PlayingTrip";
import type TripSummary from "@src/types/TripSummary";
import type Backend from "./types";

function useBackend(): Backend {
	const [device, setDevice] = useState<string | null>(null);
	const [trips, setTrips] = useState<TripSummary[]>([]);
	const [playingTrip, setPlayingTripState] = useState<PlayingTrip | null>(null);

	const handleState = useCallback((state: BackendState) => {
		const startedAt = Date.now() - (state.elapsedMs ?? 0);
		setDevice(state.device);
		if (!state.trip) {
			return setPlayingTripState(null);
		}

		return fetchTrip(state.trip)
			.then((trip) => setPlayingTripState({trip, startedAt}));
	}, []);

	const setPlayingTrip = useCallback((id: string) => {
		startTrip(id)
			.then(handleState)
			.catch(console.error);
	}, [handleState]);

	const removePlayingTrip = useCallback(() => {
		stopTrip()
			.then(handleState)
			.catch(console.error);
	}, [handleState]);

	useEffect(() => {
		fetchState()
			.then(handleState)
			.then(fetchTrips)
			.then(setTrips)
			.catch(console.error);
	}, [handleState]);

	return {device, trips, playingTrip, setPlayingTrip, removePlayingTrip};
}

export default useBackend;
