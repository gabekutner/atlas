import type {ImageRequireSource} from "react-native";
import {Image, View} from "react-native";

type FrameProps = {
	/** The sprite sheet for the current pitch */
	sheet: ImageRequireSource;

	/** The heading of the frame to show, a multiple of 5 */
	heading: number;

	/** How far to rotate the frame to cover the gap to the real heading */
	rotate: number;

	/** How visible this frame is, used to blend between two frames */
	opacity: number;
};

function Frame({sheet, heading, rotate, opacity}: FrameProps) {
	const frameIndex = heading / 5;

	return (
		<View style={{position: "absolute", width: 64, height: 64, overflow: "hidden", opacity, transform: [{rotate: `${rotate}deg`}]}}>
			<Image source={sheet} style={{width: 64 * 12, height: 64 * 6, transform: [{translateX: -(frameIndex % 12) * 64}, {translateY: -Math.floor(frameIndex / 12) * 64}]}} />
		</View>
	);
}

Frame.displayName = "Frame";

export default Frame;
