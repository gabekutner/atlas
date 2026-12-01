import {defineConfig} from "vitest/config";

export default defineConfig(
	{
		resolve: {
			tsconfigPaths: true,
		},
		test: {
			include: ["test/live/*.test.ts"],
			testTimeout: 90_000,
			hookTimeout: 30_000,
			fileParallelism: false,
		}
	}
);
