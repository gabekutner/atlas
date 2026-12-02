const CONST = {
	ATLAS_PORT: 8080,
	BACKEND_PORT: 8090,
	RETRY_MS: 2000,
	TICK_MS: 100,
	TRAIL_MS: 90_000,
	TRAIL_POINTS: 90,
	MAP: {
		STYLE: "https://tiles.openfreemap.org/styles/positron",
		CENTER: [-122.45, 37.77],
		ZOOM: 12,
	},
	COLORS: {
		REPORTS: "#e5484d",
		SNAPPED: "#a855f7",
		REAL: "#f5a524",
	},
	LAYERS: {
		MARKER: "marker",
		REPORTS: "reports",
		SNAPPED: "snapped",
		REAL_LOCATION: "realLocation",
		REAL_PATH: "realPath",
	},
} as const;

export default CONST;
