import type {ReactNode} from "react";
import type {Point} from "@gabekutner/react-native-atlas";

type MapViewProps = {
	/** The device the camera follows while isFollowing is on */
	followedDevice?: string | null;

	/** Where the camera jumps to once it's known */
	startingPoint?: Point | null;

	/** Whether the camera follows the marker, which turns off dragging, zooming, rotating and tilting the map by hand */
	isFollowing: boolean;

	/** The zoom of the map camera */
	zoom: number;

	/** The pitch of the map camera */
	pitch: number;

	/** Callback fired while the map is turned or tilted, with its current bearing and pitch */
	onViewChange?: (bearing: number, pitch: number) => void;

	/** What's drawn on the map */
	children?: ReactNode;
};

export default MapViewProps;
