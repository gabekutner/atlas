import {Image, View} from "react-native";
import Frame from "./Frame";
import sheets from "./sheets";
import type MarkerProps from "./types";

function Marker({heading, bearing, pitch}: MarkerProps) {
	const sheetPitch = Math.min(Math.round(pitch / 20) * 20, 60);
	const headingOnScreen = ((heading - bearing) % 360 + 360) % 360;
	const lowerFrameHeading = Math.floor(headingOnScreen / 5) * 5;
	const upperFrameOpacity = (headingOnScreen - lowerFrameHeading) / 5;

	return (
		<View style={{width: 86, height: 86, alignItems: "center", justifyContent: "center"}}>
			<Image source={require("../../../assets/car/shadow.png")} style={{position: "absolute", width: 86, height: 86, transform: [{scaleY: Math.cos(pitch * Math.PI / 180)}, {rotate: `${headingOnScreen}deg`}]}} />
			<Frame sheet={sheets[sheetPitch]} heading={lowerFrameHeading} rotate={headingOnScreen - lowerFrameHeading} opacity={1} />
			<Frame sheet={sheets[sheetPitch]} heading={(lowerFrameHeading + 5) % 360} rotate={headingOnScreen - lowerFrameHeading - 5} opacity={upperFrameOpacity} />
		</View>
	);
}

Marker.displayName = "Marker";

export default Marker;
