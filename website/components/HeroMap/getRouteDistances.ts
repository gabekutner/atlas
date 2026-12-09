import type {RoutePoint} from "./types";

function getRouteDistances(route: RoutePoint[]): number[] {
    const distances = [0];

    for (let point = 1; point < route.length; point += 1) {
        const x = route[point].x - route[point - 1].x;
        const y = route[point].y - route[point - 1].y;
        distances.push(distances[point - 1] + Math.sqrt(x * x + y * y));
    }

    return distances;
}

export default getRouteDistances;
