import { defineConfig } from '@playwright/test';

// Runs against an already running app: `bun run dev` (default) or the release binary
// via BASE_URL. The backend must allow private fetches (ALLOW_PRIVATE_FETCH=1) because
// the smoke test serves its RSS feed from localhost.
export default defineConfig({
	testDir: 'e2e',
	timeout: 60_000,
	use: {
		baseURL: process.env.BASE_URL ?? 'http://localhost:5173',
		channel: 'chrome',
		headless: true
	}
});
