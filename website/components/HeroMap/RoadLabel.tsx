import {useEffect, useRef, useState} from "react";

type RoadLabelProps = {
    /** The name of the road */
    name: string;

    /** When the label appears and disappears, as the key times of its animation */
    keyTimes: string;

    /** How long one loop of the animation takes */
    duration: string;
};

function RoadLabel({name, keyTimes, duration}: RoadLabelProps) {
    const text = useRef<SVGTextElement>(null);
    const [width, setWidth] = useState(148);

    useEffect(() => {
        document.fonts.ready
            .then(() => setWidth(text.current?.getComputedTextLength() || 148));
    }, []);

    return (
        <g opacity={0}>
            <rect x={30} y={-58} width={width + 24} height={36} rx={12} className="fill-white" />
            <text ref={text} x={42} y={-35} className="fill-label text-sm font-semibold">{name}</text>
            <animate attributeName="opacity" calcMode="discrete" values="0;1;0" keyTimes={keyTimes} dur={duration} repeatCount="indefinite" />
        </g>
    );
}

RoadLabel.displayName = "RoadLabel";

export default RoadLabel;
