import {useCallback} from "react";
import {Switch} from "react-native";
import type {LayerName} from "@src/types/VisibleLayers";
import Row from "./Row";

type LayerRowProps = {
	/** The layer the row turns on and off */
	layer: LayerName;

	/** What the layer is called on the page */
	label: string;

	/** The colour the layer is drawn in */
	color?: string;

	/** Whether the layer is drawn on the map */
	isVisible: boolean;

	/** Callback fired when the layer is toggled */
	onChange: (layer: LayerName, isVisible: boolean) => void;
};

function LayerRow({layer, label, color, isVisible, onChange}: LayerRowProps) {
	const handleValueChange = useCallback((value: boolean) => onChange(layer, value), [layer, onChange]);

	return (
		<Row label={label} color={color}>
			<Switch value={isVisible} onValueChange={handleValueChange} trackColor={{true: "#000000", false: "#E5E7EB"}} ios_backgroundColor={"#E5E7EB"} />
		</Row>
	);
}

LayerRow.displayName = "LayerRow";

export default LayerRow;
