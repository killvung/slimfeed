import { vi } from 'vitest';

export interface RecordedCall {
	method: string;
	path: string;
	body: unknown;
}

export function json(body: unknown, status = 200): Response {
	return new Response(JSON.stringify(body), {
		status,
		headers: { 'content-type': 'application/json' }
	});
}

/** A fetch stand-in that records each request and answers via `handler`; never hits the network. */
export function fakeFetch(handler: (req: Request) => Response | Promise<Response>) {
	const calls: RecordedCall[] = [];
	const fetch = vi.fn(async (req: Request) => {
		const text = await req.clone().text();
		const url = new URL(req.url);
		calls.push({
			method: req.method,
			path: url.pathname + url.search,
			body: text ? JSON.parse(text) : undefined
		});
		return handler(req);
	});
	return { fetch, calls };
}
