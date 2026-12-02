import {promisify} from "node:util";
import * as grpc from "@grpc/grpc-js";
import * as loader from "@grpc/proto-loader";
import CONST from "./CONST.ts";

type Fix = {
	/** When the device took the fix, in milliseconds since 1970 */
	at: number;

	/** Where the device says it is, north of the equator in degrees */
	latitude: number;

	/** Where the device says it is, east of Greenwich in degrees */
	longitude: number;

	/** How far off the device says the fix could be, in meters */
	accuracy: number;

	/** How fast the device says it's moving, in meters per second */
	speed?: number;

	/** Which way the device says it's moving, in degrees clockwise from north */
	heading?: number;
};

type Reported = {
	/** Why atlas-server didn't use the fix, when it didn't */
	rejected?: {reason: string};
};

type Atlas = {
	/** Sends one call to atlas-server's Report */
	report: (request: object, metadata: grpc.Metadata) => Promise<Reported>;

	/** Sends one call to atlas-server's Forget */
	forget: (request: object, metadata: grpc.Metadata) => Promise<object>;

	/** The key every call brings */
	metadata: grpc.Metadata;
};

/**
 * Connects to atlas-server's report port. Every call brings `key`, which is the
 * server's `ATLAS_KEY`
 */
function createAtlas(address: string, key: string): Atlas {
	const definition = loader.loadSync("atlas/v1/tracking.proto", {keepCase: true, includeDirs: [new URL("../../proto", import.meta.url).pathname]});
	const services = (grpc.loadPackageDefinition(definition).atlas as grpc.GrpcObject).v1 as grpc.GrpcObject;
	const client = new (services.Tracking as grpc.ServiceClientConstructor)(address, grpc.credentials.createInsecure());
	const metadata = new grpc.Metadata();
	metadata.set("authorization", `Bearer ${key}`);

	return {report: promisify(client.Report.bind(client)), forget: promisify(client.Forget.bind(client)), metadata};
}

/**
 * Sends a device's fix to atlas-server, which cleans it, snaps it to the road
 * and streams the result to everyone watching the device
 */
function reportFix(atlas: Atlas, device: string, fix: Fix): Promise<Reported> {
	const at = {seconds: Math.floor(fix.at / 1000), nanos: (fix.at % 1000) * 1e6};
	const point = {latitude: fix.latitude, longitude: fix.longitude};

	return atlas.report({device_id: device, fix: {at, point, accuracy: fix.accuracy, speed: fix.speed, heading: fix.heading, activity: CONST.ACTIVITY}}, atlas.metadata);
}

/**
 * Tells atlas-server to drop everything it knows about a device
 */
function forgetDevice(atlas: Atlas, device: string): Promise<object> {
	return atlas.forget({device_id: device}, atlas.metadata);
}

export type {Atlas, Fix};
export {createAtlas, forgetDevice, reportFix};
