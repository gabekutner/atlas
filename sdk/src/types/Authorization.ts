/**
 * How the SDK gets the tokens that let it watch devices.
 *
 * A token is signed by your backend with atlas-server's watch secret and lists
 * the devices it allows. The SDK asks for one when it connects, again before it
 * runs out, and again when the server refuses a device the current authorization
 * token doesn't list
 */
type Authorization = {
	/** Asks a backend for a token that allows these devices */
	fetchAuthorizationToken: (devices: string[]) => Promise<string>;
};

export default Authorization;
