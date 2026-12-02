import {useMemo} from "react";
import {CONST as ATLAS_CONST} from "@gabekutner/react-native-atlas";
import LineLayer from "@components/LineLayer";
import PointsLayer from "@components/PointsLayer";
import useElapsed from "@hooks/useElapsed";
import {getPointsBetween, getRealLocation} from "@libs/TripUtils";
import CONST from "@src/CONST";
import type TripLayersProps from "./types";

function TripLayers({playingTrip, isReportsVisible, isRealLocationVisible, isRealPathVisible}: TripLayersProps) {
	const {trip, startedAt} = playingTrip;
	const markerDelayMs = ATLAS_CONST.PLAYBACK.LEAST_DELAY_SECONDS * 1000;
	const elapsedMs = useElapsed(startedAt, trip.truth[trip.truth.length - 1].offsetMs + markerDelayMs);

	// The marker is drawn a few seconds behind live, so the real location is too
	const shownMs = elapsedMs - markerDelayMs;
	const lastSecond = Math.floor(elapsedMs / 1000);

	const reports = useMemo(() => getPointsBetween(trip.reports, lastSecond * 1000 - CONST.TRAIL_MS, lastSecond * 1000), [trip, lastSecond]);
	const realLocation = useMemo(() => getRealLocation(trip.truth, shownMs), [trip, shownMs]);
	const realPath = useMemo(() => (realLocation ? [...getPointsBetween(trip.truth, shownMs - CONST.TRAIL_MS, shownMs), realLocation] : []), [trip, shownMs, realLocation]);
	const realLocations = useMemo(() => (realLocation ? [realLocation] : []), [realLocation]);

	return (
		<>
			{isRealPathVisible && <LineLayer id="real-path" points={realPath} color={CONST.COLORS.REAL} width={2} opacity={0.6} />}
			{isRealLocationVisible && <PointsLayer id="real-location" points={realLocations} color={CONST.COLORS.REAL} radius={9} opacity={0.45} strokeWidth={2} />}
			{isReportsVisible && <PointsLayer id="reports" points={reports} color={CONST.COLORS.REPORTS} radius={3} opacity={0.7} />}
		</>
	);
}

TripLayers.displayName = "TripLayers";

export default TripLayers;
