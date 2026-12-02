type SliderProps = {
    /** The current value */
    value: number;

    /** The value at the left end */
    minimumValue: number;

    /** The value at the right end */
    maximumValue: number;

    /** How far apart the values it snaps to are */
    stepCount: number;

    /** Callback fired when the slider is dragged */
    onChange: (value: number) => void;
};

export default SliderProps;
