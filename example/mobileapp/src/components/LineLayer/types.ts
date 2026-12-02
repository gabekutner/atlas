import type {Point} from "@gabekutner/react-native-atlas";

type LineLayerProps = {
	/** A name for the layer that no other layer on the map has */
	id: string;

	/** The points the line goes through, in order */
	points: Point[];

	/** The colour of the line */
	color: string;

	/** The width of the line */
	width: number;

	/** How see-through the line is, from 0 to 1 */
	opacity?: number;
};

export default LineLayerProps;
