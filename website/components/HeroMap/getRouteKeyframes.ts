import CONST from "@website/CONST";
import getLegTime from "./getLegTime";
import type {RouteKeyframes} from "./types";

function getRouteKeyframes(stops: number[], speeds: number[], length: number): RouteKeyframes {
    const ends = [...stops, length];
    const times: number[] = [];
    const distances: number[] = [];
    let start = 0;
    let time = 0;

    for (let leg = 0; leg < ends.length; leg += 1) {
        const legLength = ends[leg] - start;

        for (let step = 0; step <= 24; step += 1) {
            const distance = (legLength * (1 - Math.cos((Math.PI * step) / 24))) / 2;

            times.push(time + getLegTime(legLength, distance, speeds[leg], leg < stops.length));
            distances.push(start + distance);
        }

        time += getLegTime(legLength, legLength, speeds[leg], true) + CONST.HERO_ROUTE.STOP_DURATION;
        start = ends[leg];
    }

    return {times, distances};
}

export default getRouteKeyframes;
