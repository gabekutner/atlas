import {useCallback, useEffect, useState} from "react";
import type {Point, Update} from "@gabekutner/react-native-atlas";
import ReactNativeAtlas from "@gabekutner/react-native-atlas";
import PointsLayer from "@components/PointsLayer";
import CONST from "@src/CONST";
import type SnappedLayerProps from "./types";

function SnappedLayer({device, isVisible}: SnappedLayerProps) {
	const [snappedPoints, setSnappedPoints] = useState<Point[]>([]);

	const handleUpdate = useCallback((update: Update) => {
		const position = update.tracked.matched?.position;
		if (update.device !== device || !position) {
			return;
		}

		setSnappedPoints((current) => [...current, position].slice(-CONST.TRAIL_POINTS));
	}, [device]);

	useEffect(() => {
		const subscription = ReactNativeAtlas.onUpdate(handleUpdate);

		return () => subscription.remove();
	}, [handleUpdate]);

	if (!isVisible) {
		return null;
	}

	return <PointsLayer id="snapped" points={snappedPoints} color={CONST.COLORS.SNAPPED} radius={3.5} />;
}

SnappedLayer.displayName = "SnappedLayer";

export default SnappedLayer;
