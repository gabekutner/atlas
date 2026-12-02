import {createHmac} from "node:crypto";
import CONST from "./CONST.ts";

/**
 * Signs a token that lets a viewer watch the listed devices for an hour.
 * atlas-server only streams a device to a viewer whose token lists it
 */
function signToken(secret: string, devices: string[]): string {
	const header = encodePart({alg: "HS256", typ: "JWT"});
	const claims = encodePart({devices, exp: Math.floor(Date.now() / 1000) + CONST.TOKEN_SECONDS});
	const signature = createHmac("sha256", secret).update(`${header}.${claims}`).digest("base64url");

	return `${header}.${claims}.${signature}`;
}

/**
 * Encodes one part of a token
 */
function encodePart(value: object): string {
	return Buffer.from(JSON.stringify(value)).toString("base64url");
}

export {signToken};
