import {useEffect, useState} from "react";
import CONST from "@src/CONST";

/**
 * Gets how long ago `startedAt` was, in milliseconds, several times a second.
 * It stops counting at `longestMs`
 */
function useElapsed(startedAt: number, longestMs: number): number {
	const [elapsed, setElapsed] = useState(0);

	useEffect(() => {
		const interval = setInterval(() => setElapsed(Math.min(Date.now() - startedAt, longestMs)), CONST.TICK_MS);

		return () => clearInterval(interval);
	}, [startedAt, longestMs]);

	return elapsed;
}

export default useElapsed;
