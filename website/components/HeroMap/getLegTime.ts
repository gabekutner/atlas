import CONST from "@website/CONST";

function getLegTime(length: number, distance: number, topSpeed: number, shouldStop: boolean): number {
    const speed = Math.min(topSpeed, Math.sqrt(CONST.HERO_ROUTE.ACCELERATION * length));
    const rampTime = speed / CONST.HERO_ROUTE.ACCELERATION;
    const rampDistance = (speed * rampTime) / 2;

    if (distance < rampDistance) {
        return Math.sqrt((2 * distance) / CONST.HERO_ROUTE.ACCELERATION);
    }

    if (!shouldStop || distance < length - rampDistance) {
        return rampTime + (distance - rampDistance) / speed;
    }

    return 2 * rampTime + (length - 2 * rampDistance) / speed - Math.sqrt((2 * (length - distance)) / CONST.HERO_ROUTE.ACCELERATION);
}

export default getLegTime;
