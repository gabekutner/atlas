import type {ReportedLocation, RoutePoint} from "./types";

function getReportedLocations(route: RoutePoint[], distances: number[]): ReportedLocation[] {
    const length = distances[distances.length - 1];
    const reportedLocations: ReportedLocation[] = [];
    let point = 0;
    let seed = 7;

    for (let distance = 0; distance < length; distance += 26) {
        while (distances[point + 1] < distance) {
            point += 1;
        }

        const progress = (distance - distances[point]) / (distances[point + 1] - distances[point]);
        seed = (seed * 1664525 + 1013904223) % 4294967296;
        const x = route[point].x + (route[point + 1].x - route[point].x) * progress + (seed / 4294967296 - 0.5) * 34;
        seed = (seed * 1664525 + 1013904223) % 4294967296;
        const y = route[point].y + (route[point + 1].y - route[point].y) * progress + (seed / 4294967296 - 0.5) * 34;
        const appearsAt = Math.max(0, (distance - 70) / length);
        const fadesAt = Math.min(1, (distance + 260) / length);

        reportedLocations.push({x, y, appearsAt, fadesAt});
    }

    return reportedLocations;
}

export default getReportedLocations;
