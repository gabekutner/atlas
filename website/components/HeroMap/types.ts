type RoutePoint = {
    /** The horizontal position of the point on the map */
    x: number;

    /** The vertical position of the point on the map */
    y: number;
};

type RouteRoad = {
    /** The name of the road */
    name: string;

    /** The position in the route of the first point on this road */
    firstPoint: number;

    /** How fast the marker drives on this road */
    speed: number;

    /** How far before this road the marker stops */
    stopDistance: number;
};

type ReportedLocation = {
    /** The horizontal position of the reported location on the map */
    x: number;

    /** The vertical position of the reported location on the map */
    y: number;

    /** How far through the route the marker is when the reported location appears, from 0 to 1 */
    appearsAt: number;

    /** How far through the route the marker is when the reported location fades, from 0 to 1 */
    fadesAt: number;
};

type RouteKeyframes = {
    /** The number of seconds into the animation each keyframe is */
    times: number[];

    /** How far along the route the marker is at each keyframe */
    distances: number[];
};

type HeroMapProps = {
    /** The path of the picture of the streets */
    image: string;

    /** The part of the picture that is shown, as an SVG view box */
    viewBox: string;

    /** The points the marker drives through, in order */
    route: RoutePoint[];

    /** The roads the route follows, in order */
    roads: RouteRoad[];

    /** Whether the whole view box stays in view, with the picture spilling past it */
    isContained?: boolean;

    /** Whether the reported locations and the road name are left out */
    isSimple?: boolean;
};

export default HeroMapProps;
export type {RoutePoint, RouteRoad, ReportedLocation, RouteKeyframes};
