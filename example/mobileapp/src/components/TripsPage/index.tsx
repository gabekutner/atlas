import {useEffect, useRef} from "react";
import {Animated, Easing, Platform, Pressable, ScrollView, Text, useWindowDimensions, View} from "react-native";
import Button from "@components/Button";
import TripRow from "./TripRow";
import type TripsPageProps from "./types";

function TripsPage({isVisible, trips, playingTripID, onBack, onTripPress, onStopPress}: TripsPageProps) {
	const {height: screenHeight} = useWindowDimensions();
	const pageProgress = useRef(new Animated.Value(0)).current;

	useEffect(() => {
		Animated.timing(pageProgress, {toValue: isVisible ? 1 : 0, duration: 300, easing: Easing.out(Easing.cubic), useNativeDriver: true}).start();
	}, [isVisible, pageProgress]);

	const pageTranslateY = pageProgress.interpolate({inputRange: [0, 1], outputRange: [screenHeight, 0]});

	return (
		<Animated.View pointerEvents={isVisible ? "auto" : "none"} style={{position: "absolute", top: 0, left: 0, right: 0, bottom: 0, paddingTop: Platform.select({ios: 64, default: 32}), paddingHorizontal: 20, paddingBottom: Platform.select({ios: 40, default: 24}), gap: 20, backgroundColor: "#ffffff", transform: [{translateY: pageTranslateY}]}}>
			<View style={{flexDirection: "row", alignItems: "center", justifyContent: "space-between"}}>
				<Pressable onPress={onBack} hitSlop={12}>
					<Text style={{fontSize: 18}}>{"<  Back"}</Text>
				</Pressable>
				<Text style={{fontSize: 24, fontWeight: "700"}}>{"Trips"}</Text>
				<Text style={{fontSize: 18, opacity: 0}}>{"<  Back"}</Text>
			</View>
			<ScrollView style={{flex: 1, marginHorizontal: -14}} contentContainerStyle={{gap: 4, paddingBottom: 20}} showsVerticalScrollIndicator={false}>
				{trips.map((trip) => (
					<TripRow key={trip.id} trip={trip} isPlaying={trip.id === playingTripID} onPress={onTripPress} />
				))}
			</ScrollView>
			{!!playingTripID && <Button label="Stop Trip" onPress={onStopPress} />}
		</Animated.View>
	);
}

TripsPage.displayName = "TripsPage";

export default TripsPage;
