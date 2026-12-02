import {useCallback, useEffect, useMemo, useRef} from "react";
import type {GestureResponderEvent, LayoutChangeEvent} from "react-native";
import {PanResponder, View} from "react-native";
import type SliderProps from "./types";

function Slider({value, minimumValue, maximumValue, stepCount, onChange}: SliderProps) {
    const trackWidth = useRef(0);
    const latestProps = useRef({value, minimumValue, maximumValue, stepCount, onChange});

    const handleLayout = useCallback((event: LayoutChangeEvent) => {
        trackWidth.current = event.nativeEvent.layout.width;
    }, []);

    const handleDrag = useCallback((event: GestureResponderEvent) => {
        const props = latestProps.current;
        const fraction = Math.min(Math.max(event.nativeEvent.locationX / Math.max(trackWidth.current, 1), 0), 1);
		const nextValue = Math.round((props.minimumValue + fraction * (props.maximumValue - props.minimumValue)) / props.stepCount) * props.stepCount;
		if (nextValue !== props.value) {
			props.onChange(nextValue);
		}
    }, []);

	const panResponder = useMemo(() => PanResponder.create(
        {
            onStartShouldSetPanResponder: () => true, 
            onMoveShouldSetPanResponder: () => true, 
            onPanResponderGrant: handleDrag, 
            onPanResponderMove: handleDrag, 
            onPanResponderTerminationRequest: () => false,
        }
    ), [handleDrag]);

    useEffect(() => {
        latestProps.current = {value, minimumValue, maximumValue, stepCount, onChange};
    }, [value, minimumValue, maximumValue, stepCount, onChange]);

    const fraction = (value - minimumValue) / (maximumValue - minimumValue);

    return (
        <View onLayout={handleLayout} style={{height: 36, marginHorizontal: 14, justifyContent: "center"}} {...panResponder.panHandlers}>
            <View pointerEvents="none" style={{height: 4, borderRadius: 2, backgroundColor: "#E5E7EB"}}>
                <View style={{width: `${fraction * 100}%`, height: 4, borderRadius: 2, backgroundColor: "#000000"}} />
            </View>
            <View pointerEvents="none" style={{position: "absolute", left: `${fraction * 100}%`, marginLeft: -14, width: 28, height: 28, borderRadius: 14, backgroundColor: "#ffffff", shadowColor: "#000000", shadowOpacity: 0.25, shadowRadius: 3, shadowOffset: {width: 0, height: 1}, elevation: 3}} /> 
        </View>
    );
}

Slider.displayName = "Slider";

export default Slider;
