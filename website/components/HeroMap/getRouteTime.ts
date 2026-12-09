import CONST from "@website/CONST";
import getLegTime from "./getLegTime";

function getRouteTime(stops: number[], speeds: number[], length: number, distance: number): number {
    const ends = [...stops, length];
    let leg = 0;
    let start = 0;
    let time = 0;

    while (leg < stops.length && ends[leg] < distance) {
        time += getLegTime(ends[leg] - start, ends[leg] - start, speeds[leg], true) + CONST.HERO_ROUTE.STOP_DURATION;
        start = ends[leg];
        leg += 1;
    }

    return time + getLegTime(ends[leg] - start, Math.max(0, distance - start), speeds[leg], leg < stops.length);
}

export default getRouteTime;
