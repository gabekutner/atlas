/** What happened when the SDK asked the backend for an authorization token */
type AuthorizationEvent = {
	/** Whether the `fetchAuthorizationToken` endpoint gave a token */
	success: boolean;

	/** The devices the token was asked for */
	devices: string[];

	/** Why the `fetchAuthorizationToken` endpoint failed */
	error?: string;
};

export default AuthorizationEvent;
