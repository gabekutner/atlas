import {useMemo} from "react";
import {GeoJSONSource, Layer} from "@maplibre/maplibre-react-native";
import type PointsLayerProps from "./types";

function PointsLayer({id, points, color, radius, opacity = 1, strokeWidth = 0}: PointsLayerProps) {
	const dots = useMemo<GeoJSON.Feature<GeoJSON.MultiPoint>>(() => ({type: "Feature", properties: {}, geometry: {type: "MultiPoint", coordinates: points.map((point) => [point.longitude, point.latitude])}}), [points]);

	if (points.length === 0) {
		return null;
	}

	return (
		<GeoJSONSource id={id} data={dots}>
			<Layer type="circle" id={`${id}-dots`} paint={{"circle-color": color, "circle-radius": radius, "circle-opacity": opacity, "circle-stroke-color": color, "circle-stroke-width": strokeWidth}} />
		</GeoJSONSource>
	);
}

PointsLayer.displayName = "PointsLayer";

export default PointsLayer;
