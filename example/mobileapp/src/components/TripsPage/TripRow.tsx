import {useCallback} from "react";
import {Pressable, Text} from "react-native";
import type TripSummary from "@src/types/TripSummary";

type TripRowProps = {
	/** The trip the row plays */
	trip: TripSummary;

	/** Whether the trip is the one playing */
	isPlaying: boolean;

	/** Callback fired when the trip is picked to play */
	onPress: (id: string) => void;
};

function TripRow({trip, isPlaying, onPress}: TripRowProps) {
	const handlePress = useCallback(() => onPress(trip.id), [trip.id, onPress]);

	return (
		<Pressable onPress={handlePress} style={{flexDirection: "row", alignItems: "center", justifyContent: "space-between", minHeight: 52, paddingHorizontal: 14, borderRadius: 14, borderCurve: "continuous", backgroundColor: isPlaying ? "#E5E7EB" : "transparent"}}>
			<Text style={{fontSize: 18}}>{trip.name}</Text>
			<Text style={{fontSize: 18, color: "#6B7280"}}>{isPlaying ? "Playing" : `${Math.round(trip.seconds / 60)} min`}</Text>
		</Pressable>
	);
}

TripRow.displayName = "TripRow";

export default TripRow;
