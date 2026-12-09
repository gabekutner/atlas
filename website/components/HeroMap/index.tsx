import {useEffect, useRef, useState} from "react";
import getReportedLocations from "./getReportedLocations";
import getRouteDistances from "./getRouteDistances";
import getRouteKeyframes from "./getRouteKeyframes";
import getRoutePath from "./getRoutePath";
import getRouteTime from "./getRouteTime";
import RoadLabel from "./RoadLabel";
import type HeroMapProps from "./types";

function HeroMap({image, viewBox, route, roads, isContained = false, isSimple = false}: HeroMapProps) {
    const svg = useRef<SVGSVGElement>(null);
    const [isMounted, setIsMounted] = useState(false);
    const distances = getRouteDistances(route);
    const length = distances[distances.length - 1];
    const reportedLocations = getReportedLocations(route, distances);
    const path = getRoutePath(route);
    const stops = roads.slice(1).map((road) => distances[road.firstPoint] - road.stopDistance);
    const speeds = roads.map((road) => road.speed);
    const keyframes = getRouteKeyframes(stops, speeds, length);
    const duration = keyframes.times[keyframes.times.length - 1];
    const keyTimes = keyframes.times.map((time) => (time / duration).toFixed(4)).join(";");
    const keyPoints = keyframes.distances.map((distance) => (distance / length).toFixed(4)).join(";");

    useEffect(() => {
        svg.current?.setCurrentTime(0);
        setIsMounted(true);
    }, []);

    return (
        <svg ref={svg} viewBox={viewBox} preserveAspectRatio={isContained ? "xMidYMid meet" : "xMidYMid slice"} className={`absolute inset-0 h-full w-full ${isContained ? "overflow-visible" : ""}`}>
            <image href={image} width={1440} height={820} />
            {isContained && <image href="/hero-map-fade.svg" width={1440} height={820} />}
            <path d={path} fill="none" strokeWidth={7} strokeLinecap="round" strokeLinejoin="round" className="stroke-route-ahead" />
            {isMounted && (
                <g opacity={0}>
                    <animate attributeName="opacity" values="0;1;1;0" keyTimes={`0;${(0.6 / duration).toFixed(4)};${(1 - 0.6 / duration).toFixed(4)};1`} dur={`${duration.toFixed(2)}s`} repeatCount="indefinite" />
                    {!isSimple && reportedLocations.map((reportedLocation, index) => (
                        <circle key={index} cx={reportedLocation.x.toFixed(1)} cy={reportedLocation.y.toFixed(1)} r={4.2} opacity={0} className="fill-reported">
                            <animate attributeName="opacity" calcMode="discrete" values="0;0.9;0.25" keyTimes={`0;${(getRouteTime(stops, speeds, length, reportedLocation.appearsAt * length) / duration).toFixed(4)};${(getRouteTime(stops, speeds, length, reportedLocation.fadesAt * length) / duration).toFixed(4)}`} dur={`${duration.toFixed(2)}s`} repeatCount="indefinite" />
                        </circle>
                    ))}
                    <path d={path} pathLength={1} fill="none" strokeWidth={7} strokeLinecap="round" strokeLinejoin="round" strokeDasharray={1} strokeDashoffset={1} className="stroke-route">
                        <animate attributeName="stroke-dashoffset" values={keyframes.distances.map((distance) => (1 - distance / length).toFixed(4)).join(";")} keyTimes={keyTimes} dur={`${duration.toFixed(2)}s`} repeatCount="indefinite" />
                    </path>
                    <g>
                        <animateMotion path={path} rotate="auto" calcMode="linear" keyPoints={keyPoints} keyTimes={keyTimes} dur={`${duration.toFixed(2)}s`} repeatCount="indefinite" />
                        <ellipse cx={-1} cy={2} rx={22} ry={13} className="fill-black/35" />
                        <rect x={-20} y={-11} width={40} height={22} rx={8} className="fill-white" />
                        <rect x={-1} y={-8.5} width={10} height={17} rx={3.5} className="fill-panel" />
                        <rect x={-14} y={-8} width={7} height={16} rx={3} className="fill-panel/75" />
                    </g>
                    {!isSimple && (
                        <g>
                            <animateMotion path={path} calcMode="linear" keyPoints={keyPoints} keyTimes={keyTimes} dur={`${duration.toFixed(2)}s`} repeatCount="indefinite" />
                            {roads.map((road, index) => (
                                <RoadLabel key={road.name} name={road.name} keyTimes={`0;${(getRouteTime(stops, speeds, length, distances[road.firstPoint]) / duration).toFixed(4)};${(getRouteTime(stops, speeds, length, distances[roads[index + 1]?.firstPoint ?? route.length - 1]) / duration).toFixed(4)}`} duration={`${duration.toFixed(2)}s`} />
                            ))}
                        </g>
                    )}
                </g>
            )}
        </svg>
    );
}

HeroMap.displayName = "HeroMap";

export default HeroMap;
