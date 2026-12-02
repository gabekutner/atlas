import {Pressable, Text, View} from "react-native";
import type {RowProps} from "./types";

function Row({label, value, color, onPress, children}: RowProps) {
	return (
		<Pressable onPress={onPress} disabled={!onPress} style={{flexDirection: "row", alignItems: "center", justifyContent: "space-between", minHeight: 32}}>
			<View style={{flexDirection: "row", alignItems: "center", gap: 10}}>
				{!!color && <View style={{width: 12, height: 12, borderRadius: 6, backgroundColor: color}} />}
				<Text style={{fontSize: 18}}>{label}</Text>
			</View>
			{!!value && <Text style={{fontSize: 18, color: "#6B7280"}}>{value}</Text>}
			{children}
		</Pressable>
	);
}

Row.displayName = "Row";

export default Row;
