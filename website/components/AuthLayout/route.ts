import type {RoutePoint, RouteRoad} from "@components/HeroMap/types";

const route: RoutePoint[] = [
    {x: 652.1, y: 633.4},
    {x: 650.2, y: 615.9},
    {x: 650.8, y: 582.3},
    {x: 646.6, y: 566.3},
    {x: 638.7, y: 546.5},
    {x: 639.3, y: 529},
    {x: 659.9, y: 490.8},
    {x: 730.9, y: 411.5},
    {x: 763.1, y: 378.7},
    {x: 766.7, y: 365},
    {x: 756.4, y: 318.5},
    {x: 755.8, y: 296.4},
    {x: 768.5, y: 253.7},
    {x: 781.3, y: 217.8},
    {x: 789.2, y: 198.8},
    {x: 801.9, y: 175.1},
    {x: 723, y: 121},
    {x: 704.2, y: 98.1},
    {x: 664.2, y: 38.6},
];

const roads: RouteRoad[] = [
    {name: "Arguello Boulevard", firstPoint: 0, speed: 36, stopDistance: 0},
    {name: "Sheridan Avenue", firstPoint: 15, speed: 36, stopDistance: 34},
];

export {route, roads};
