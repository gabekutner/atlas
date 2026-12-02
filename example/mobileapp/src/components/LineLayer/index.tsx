import {useMemo} from "react";
import {GeoJSONSource, Layer} from "@maplibre/maplibre-react-native";
import type LineLayerProps from "./types";

function LineLayer({id, points, color, width, opacity = 1}: LineLayerProps) {
	const line = useMemo<GeoJSON.Feature<GeoJSON.LineString>>(() => ({type: "Feature", properties: {}, geometry: {type: "LineString", coordinates: points.map((point) => [point.longitude, point.latitude])}}), [points]);

	if (points.length < 2) {
		return null;
	}

	return (
		<GeoJSONSource id={id} data={line}>
			<Layer type="line" id={`${id}-line`} layout={{"line-cap": "round", "line-join": "round"}} paint={{"line-color": color, "line-width": width, "line-opacity": opacity}} />
		</GeoJSONSource>
	);
}

LineLayer.displayName = "LineLayer";

export default LineLayer;
