import {useCallback, useState} from "react";
import {Modal, Platform, ScrollView, Switch, Text, View} from "react-native";
import {useConnectionState} from "@gabekutner/react-native-atlas";
import Button from "@components/Button";
import Slider from "@components/Slider";
import TripsPage from "@components/TripsPage";
import CONST from "@src/CONST";
import LayerRow from "./LayerRow";
import Row from "./Row";
import type SettingsPageProps from "./types";

function SettingsPage({isVisible, isFollowing, zoom, pitch, visibleLayers, trips, playingTripID, onClose, onFollowingChange, onZoomChange, onPitchChange, onLayerChange, onTripPress, onStopPress}: SettingsPageProps) {
	const [isTripsVisible, setIsTripsVisible] = useState(false);
	const connection = useConnectionState();
	const playingTripName = trips.find((trip) => trip.id === playingTripID)?.name ?? "None";

	const handleOpenTrips = useCallback(() => setIsTripsVisible(true), []);
	const handleCloseTrips = useCallback(() => setIsTripsVisible(false), []);

	const handleClose = useCallback(() => {
		setIsTripsVisible(false);
		onClose();
	}, [onClose]);

	return (
		<Modal visible={isVisible} animationType="slide" presentationStyle="fullScreen" onRequestClose={handleClose}>
			<View style={{flex: 1, paddingTop: Platform.select({ios: 64, default: 32}), paddingHorizontal: 20, paddingBottom: Platform.select({ios: 40, default: 24}), gap: 20, backgroundColor: "#ffffff"}}>
				<Text style={{fontSize: 24, fontWeight: "700"}}>{"Settings"}</Text>
				<ScrollView style={{flex: 1}} contentContainerStyle={{gap: 22, paddingBottom: 20}} showsVerticalScrollIndicator={false}>
					<Row label="Connection" value={connection} />
					<Row label="Trip" value={`${playingTripName}  >`} onPress={handleOpenTrips} />
					<Row label="Should follow the marker?">
						<Switch value={isFollowing} onValueChange={onFollowingChange} trackColor={{true: "#000000", false: "#E5E7EB"}} ios_backgroundColor={"#E5E7EB"} />
					</Row>
					<View>
						<Row label="Zoom" value={`${zoom}`} />
						<Slider value={zoom} minimumValue={12} maximumValue={19} stepCount={0.5} onChange={onZoomChange} />
					</View>
					<View>
						<Row label="Pitch" value={`${pitch}`} />
						<Slider value={pitch} minimumValue={0} maximumValue={45} stepCount={5} onChange={onPitchChange} />
					</View>
					<Text style={{fontSize: 14, fontWeight: "600", color: "#6B7280", marginTop: 10}}>{"LAYERS"}</Text>
					<LayerRow layer={CONST.LAYERS.MARKER} label="Marker" isVisible={visibleLayers.marker} onChange={onLayerChange} />
					<LayerRow layer={CONST.LAYERS.SNAPPED} label="Snapped locations" color={CONST.COLORS.SNAPPED} isVisible={visibleLayers.snapped} onChange={onLayerChange} />
					<LayerRow layer={CONST.LAYERS.REPORTS} label="Reported locations" color={CONST.COLORS.REPORTS} isVisible={visibleLayers.reports} onChange={onLayerChange} />
					<LayerRow layer={CONST.LAYERS.REAL_LOCATION} label="Real location" color={CONST.COLORS.REAL} isVisible={visibleLayers.realLocation} onChange={onLayerChange} />
					<LayerRow layer={CONST.LAYERS.REAL_PATH} label="Real path" color={CONST.COLORS.REAL} isVisible={visibleLayers.realPath} onChange={onLayerChange} />
				</ScrollView>
				<Button label="Close Settings" onPress={handleClose} />
			</View>
			<TripsPage isVisible={isTripsVisible} trips={trips} playingTripID={playingTripID} onBack={handleCloseTrips} onTripPress={onTripPress} onStopPress={onStopPress} />
		</Modal>
	);
}

SettingsPage.displayName = "SettingsPage";

export default SettingsPage;
