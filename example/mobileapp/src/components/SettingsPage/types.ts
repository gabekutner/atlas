import type {ReactNode} from "react";
import type TripSummary from "@src/types/TripSummary";
import type {LayerName} from "@src/types/VisibleLayers";
import type VisibleLayers from "@src/types/VisibleLayers";

type RowProps = {
	/** What the row is about */
	label: string;

	/** The value shown at the right of the row */
	value?: string;

	/** The colour of the dot before the label, when the row is about something drawn on the map */
	color?: string;

	/** Callback fired when the row is pressed */
	onPress?: () => void;

	/** What's shown at the right of the row in place of a value, such as a switch */
	children?: ReactNode;
};

type SettingsPageProps = {
	/** Whether the page is open */
	isVisible: boolean;

	/** Whether the map camera is following the marker */
	isFollowing: boolean;

	/** The zoom of the map camera */
	zoom: number;

	/** The pitch of the map camera */
	pitch: number;

	/** Whether each layer is drawn on the map */
	visibleLayers: VisibleLayers;

	/** The trips the backend can play */
	trips: TripSummary[];

	/** The ID of the trip that's playing, if any */
	playingTripID: string | null;

	/** Callback fired to close the page */
	onClose: () => void;

	/** Callback fired when the isFollowing boolean is toggled */
	onFollowingChange: (isFollowing: boolean) => void;

	/** Callback fired when the zoom number is changed */
	onZoomChange: (zoom: number) => void;

	/** Callback fired when the pitch is changed */
	onPitchChange: (pitch: number) => void;

	/** Callback fired when a layer is toggled */
	onLayerChange: (layer: LayerName, isVisible: boolean) => void;

	/** Callback fired when a trip is picked to play */
	onTripPress: (id: string) => void;

	/** Callback fired to stop the trip that's playing */
	onStopPress: () => void;
};

export type {RowProps};
export default SettingsPageProps;
