import {useMarker} from "@gabekutner/react-native-atlas";
import {Marker as MapLibreMarker} from "@maplibre/maplibre-react-native";
import Marker from "@components/Marker";
import type MarkerLayerProps from "./types";

function MarkerLayer({device, bearing, pitch}: MarkerLayerProps) {
	const marker = useMarker(device);

	if (!marker) {
		return null;
	}

	return (
		<MapLibreMarker lngLat={[marker.position.longitude, marker.position.latitude]}>
			<Marker heading={marker.heading} bearing={bearing} pitch={pitch} />
		</MapLibreMarker>
	);
}

MarkerLayer.displayName = "MarkerLayer";

export default MarkerLayer;
