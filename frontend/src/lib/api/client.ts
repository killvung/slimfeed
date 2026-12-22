import createClient from 'openapi-fetch';
import { goto } from '$app/navigation';
import type { paths } from './schema';

export interface ApiOptions {
	fetch?: (input: Request) => Promise<Response>;
	onUnauthorized: () => void;
}

export type Api = ReturnType<typeof createApi>;

// A 401 from these is an expected answer: bad credentials are shown inline on the auth
// pages, and the (app) layout turns a 401 from /api/me into its own redirect.
function handlesOwn401(schemaPath: string): boolean {
	return schemaPath.startsWith('/api/auth/') || schemaPath === '/api/me';
}

export function createApi({ fetch, onUnauthorized }: ApiOptions) {
	const client = createClient<paths>({ baseUrl: '', fetch });
	client.use({
		onResponse({ response, schemaPath }) {
			if (response.status === 401 && !handlesOwn401(schemaPath)) onUnauthorized();
		}
	});
	return client;
}

export const api = createApi({ onUnauthorized: () => void goto('/login') });

/** The `ErrorBody.error` message of a failed call, or `fallback` if the body isn't one. */
export function errorText(error: unknown, fallback: string): string {
	if (typeof error === 'object' && error !== null && 'error' in error) {
		const message = (error as { error: unknown }).error;
		if (typeof message === 'string' && message) return message;
	}
	return fallback;
}
