import {Pressable, Text} from "react-native";
import type ButtonProps from "./types";

function Button({label, onPress}: ButtonProps) {
	return (
		<Pressable onPress={onPress} style={({pressed}) => ({height: 56, alignItems: "center", justifyContent: "center", borderRadius: 100, borderCurve: "continuous", backgroundColor: "#000000", opacity: pressed ? 0.8 : 1})}>
			<Text style={{fontSize: 17, fontWeight: "600", color: "#ffffff"}}>{label}</Text>
		</Pressable>
	);
}

Button.displayName = "Button";

export default Button;
