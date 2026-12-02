import {useCallback, useEffect, useState} from "react";
import {Platform, View} from "react-native";
import ReactNativeAtlas from "@gabekutner/react-native-atlas";
import Button from "@components/Button";
import MapView from "@components/MapView";
import MarkerLayer from "@components/MarkerLayer";
import SettingsPage from "@components/SettingsPage";
import SnappedLayer from "@components/SnappedLayer";
import TripLayers from "@components/TripLayers";
import useBackend from "@hooks/useBackend";
import {fetchAuthorizationToken, getAtlasURL} from "@libs/Backend";
import type {LayerName} from "@src/types/VisibleLayers";
import type VisibleLayers from "@src/types/VisibleLayers";

function App() {
	const [mapViewZoom, setMapViewZoom] = useState(16);
	const [mapViewPitch, setMapViewPitch] = useState(15);
	const [mapViewBearing, setMapViewBearing] = useState(0);
	const [mapViewCurrentPitch, setMapViewCurrentPitch] = useState(15);
	const [isFollowingMarker, setIsFollowingMarker] = useState(true);
	const [isSettingsVisible, setIsSettingsVisible] = useState(false);
	const [visibleLayers, setVisibleLayers] = useState<VisibleLayers>({marker: true, reports: true, snapped: true, realLocation: true, realPath: true});
	const {device, trips, playingTrip, setPlayingTrip, removePlayingTrip} = useBackend();

	const handleViewChange = useCallback((bearing: number, pitch: number) => {
		setMapViewBearing(bearing);
		setMapViewCurrentPitch(pitch);
	}, []);

	const handleLayerChange = useCallback((layer: LayerName, isVisible: boolean) => {
		setVisibleLayers((current) => ({...current, [layer]: isVisible}));
	}, []);

	const handleOpenSettings = useCallback(() => setIsSettingsVisible(true), []);
	const handleCloseSettings = useCallback(() => setIsSettingsVisible(false), []);

	useEffect(() => {
		// Tell the SDK where atlas-server is and how to get a token, then connect
		ReactNativeAtlas.ready({url: getAtlasURL(), authorization: {fetchAuthorizationToken}})
			.then(ReactNativeAtlas.connect);

		return ReactNativeAtlas.disconnect;
	}, []);

	return (
		<View style={{flex: 1}}>
			<MapView followedDevice={device} startingPoint={playingTrip?.trip.truth[0]} isFollowing={isFollowingMarker} zoom={mapViewZoom} pitch={mapViewPitch} onViewChange={handleViewChange}>
				{playingTrip && <TripLayers playingTrip={playingTrip} isReportsVisible={visibleLayers.reports} isRealLocationVisible={visibleLayers.realLocation} isRealPathVisible={visibleLayers.realPath} />}
				{device && <SnappedLayer key={playingTrip?.startedAt} device={device} isVisible={visibleLayers.snapped} />}
				{device && visibleLayers.marker && <MarkerLayer device={device} bearing={mapViewBearing} pitch={mapViewCurrentPitch} />}
			</MapView>
			<View style={{position: "absolute", left: 20, right: 20, bottom: Platform.select({ios: 40, default: 24})}}>
				<Button label="Open Settings" onPress={handleOpenSettings} />
			</View>
			<SettingsPage isVisible={isSettingsVisible} isFollowing={isFollowingMarker} zoom={mapViewZoom} pitch={mapViewPitch} visibleLayers={visibleLayers} trips={trips} playingTripID={playingTrip?.trip.id ?? null} onClose={handleCloseSettings} onFollowingChange={setIsFollowingMarker} onZoomChange={setMapViewZoom} onPitchChange={setMapViewPitch} onLayerChange={handleLayerChange} onTripPress={setPlayingTrip} onStopPress={removePlayingTrip} />
		</View>
	);
}

App.displayName = "App";

export default App;
