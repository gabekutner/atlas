import type {RoutePoint} from "./types";

function getRoutePath(route: RoutePoint[]): string {
    let path = `M${route[0].x} ${route[0].y}`;

    for (let point = 1; point < route.length - 1; point += 1) {
        const previous = route[point - 1];
        const current = route[point];
        const next = route[point + 1];
        const lengthIn = Math.sqrt((current.x - previous.x) ** 2 + (current.y - previous.y) ** 2);
        const lengthOut = Math.sqrt((next.x - current.x) ** 2 + (next.y - current.y) ** 2);
        const radius = Math.min(14, lengthIn / 2, lengthOut / 2);
        const startX = current.x - ((current.x - previous.x) / lengthIn) * radius;
        const startY = current.y - ((current.y - previous.y) / lengthIn) * radius;
        const endX = current.x + ((next.x - current.x) / lengthOut) * radius;
        const endY = current.y + ((next.y - current.y) / lengthOut) * radius;

        path += ` L${startX.toFixed(1)} ${startY.toFixed(1)} Q${current.x} ${current.y} ${endX.toFixed(1)} ${endY.toFixed(1)}`;
    }

    return `${path} L${route[route.length - 1].x} ${route[route.length - 1].y}`;
}

export default getRoutePath;
