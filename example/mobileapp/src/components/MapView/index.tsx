import {useCallback, useEffect, useRef} from "react";
import type {NativeSyntheticEvent} from "react-native";
import {useMarker} from "@gabekutner/react-native-atlas";
import type {CameraRef, ViewStateChangeEvent} from "@maplibre/maplibre-react-native";
import {Camera, Map} from "@maplibre/maplibre-react-native";
import CONST from "@src/CONST";
import type MapViewProps from "./types";

function MapView({followedDevice, startingPoint, isFollowing, zoom, pitch, onViewChange, children}: MapViewProps) {
	const cameraRef = useRef<CameraRef>(null);
	const followedMarker = useMarker(followedDevice ?? "");

	const handleRegionChange = useCallback((event: NativeSyntheticEvent<ViewStateChangeEvent>) => {
		onViewChange?.(Math.round(event.nativeEvent.bearing), Math.round(event.nativeEvent.pitch));
	}, [onViewChange]);

	useEffect(() => {
		if (startingPoint) {
			cameraRef.current?.jumpTo({center: [startingPoint.longitude, startingPoint.latitude]});
		}
	}, [startingPoint]);

	useEffect(() => {
		cameraRef.current?.setStop({zoom, pitch, duration: 200});
	}, [zoom, pitch]);

	useEffect(() => {
		if (isFollowing && followedMarker) {
			cameraRef.current?.jumpTo({center: [followedMarker.position.longitude, followedMarker.position.latitude], zoom, pitch});
		}
	}, [isFollowing, followedMarker, zoom, pitch]);

	return (
		<Map style={{flex: 1}} mapStyle={CONST.MAP.STYLE} dragPan={!isFollowing} touchZoom={!isFollowing} touchRotate={!isFollowing} touchPitch={!isFollowing} onRegionIsChanging={handleRegionChange} onRegionDidChange={handleRegionChange}>
			<Camera ref={cameraRef} initialViewState={{center: [CONST.MAP.CENTER[0], CONST.MAP.CENTER[1]], zoom: CONST.MAP.ZOOM}} />
			{children}
		</Map>
	);
}

MapView.displayName = "MapView";

export default MapView;
