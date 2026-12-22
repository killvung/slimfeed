import { describe, expect, it, vi } from 'vitest';
import { isRedirect } from '@sveltejs/kit';
import { goto } from '$app/navigation';
import { session } from '#lib/session.svelte.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import { load } from './+layout';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

type LoadEvent = Parameters<typeof load>[0];

function loadWith(fetch: ReturnType<typeof fakeFetch>['fetch']) {
	return load({ fetch } as unknown as LoadEvent);
}

describe('(app) layout load', () => {
	it('returns and stores the user when /api/me succeeds', async () => {
		const { fetch, calls } = fakeFetch(() => json({ username: 'alice' }));

		const data = await loadWith(fetch);

		expect(calls).toEqual([{ method: 'GET', path: '/api/me', body: undefined }]);
		expect(data).toEqual({ user: { username: 'alice' } });
		expect(session.user).toEqual({ username: 'alice' });
	});

	it('redirects to /login when /api/me returns 401', async () => {
		session.user = { username: 'stale' };
		const { fetch } = fakeFetch(() => json({ error: 'not logged in' }, 401));

		const thrown = await Promise.resolve(loadWith(fetch)).then(
			() => undefined,
			(e: unknown) => e
		);

		expect(isRedirect(thrown)).toBe(true);
		expect(thrown).toMatchObject({ status: 307, location: '/login' });
		expect(session.user).toBeNull();
		expect(goto).not.toHaveBeenCalled();
	});
});
