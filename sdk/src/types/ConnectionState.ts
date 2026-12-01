import CONST from "@src/CONST.ts";
import type ValueOf from "@utils/ValueOf.ts";

/**
 * Where the connection to atlas-server stands. It's connecting while the first
 * connection opens, and connected once it's authorized and receiving updates.
 * It's reconnecting while the connection has dropped and the SDK waits to try
 * again, and disconnected before connecting or after disconnecting
 */
type ConnectionState = ValueOf<typeof CONST.CONNECTION.STATE>;

export default ConnectionState;
