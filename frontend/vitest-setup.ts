import '@testing-library/jest-dom/vitest';

// Vitest runs on Bun here, whose Request rejects relative URLs; browsers resolve them
// against the page, which is what the app's `baseUrl: ''` client relies on.
const BaseRequest = globalThis.Request;
globalThis.Request = class extends BaseRequest {
	constructor(input: RequestInfo | URL, init?: RequestInit) {
		super(typeof input === 'string' ? new URL(input, location.href) : input, init);
	}
} as typeof Request;
