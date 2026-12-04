import { defineConfig } from "cf/config";

export default defineConfig({
	worker: {
		name: "aoc-2026-writeup",
		compatibilityDate: "2026-12-01",
		entrypoint: "./workers/app.ts",
		observability: {
			enabled: true,
		},
	},
});
