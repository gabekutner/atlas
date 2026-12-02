import type {Point} from "@gabekutner/react-native-atlas";

type PointsLayerProps = {
	/** A name for the layer that no other layer on the map has */
	id: string;

	/** The points to draw a dot at */
	points: Point[];

	/** The colour of the dots */
	color: string;

	/** The radius of the dots */
	radius: number;

	/** How see-through the dots are, from 0 to 1 */
	opacity?: number;

	/** The width of the solid ring around each dot */
	strokeWidth?: number;
};

export default PointsLayerProps;
