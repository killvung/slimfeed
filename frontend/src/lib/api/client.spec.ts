import { beforeEach, describe, expect, it, vi } from 'vitest';
import { goto } from '$app/navigation';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import { api, createApi } from './client';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const unauthorized = () => json({ error: 'not logged in' }, 401);

describe('createApi', () => {
	it('calls onUnauthorized on a 401 from a protected endpoint', async () => {
		const { fetch } = fakeFetch(unauthorized);
		const onUnauthorized = vi.fn();
		const client = createApi({ fetch, onUnauthorized });

		const { error } = await client.GET('/api/connectors');

		expect(error).toEqual({ error: 'not logged in' });
		expect(onUnauthorized).toHaveBeenCalledOnce();
	});

	it('does not redirect on a 401 from /api/auth/login', async () => {
		const { fetch } = fakeFetch(() => json({ error: 'invalid credentials' }, 401));
		const onUnauthorized = vi.fn();
		const client = createApi({ fetch, onUnauthorized });

		const { error } = await client.POST('/api/auth/login', {
			body: { username: 'alice', password: 'wrong-password' }
		});

		expect(error).toEqual({ error: 'invalid credentials' });
		expect(onUnauthorized).not.toHaveBeenCalled();
	});

	it('does not redirect on a 401 from /api/me', async () => {
		const { fetch } = fakeFetch(unauthorized);
		const onUnauthorized = vi.fn();
		const client = createApi({ fetch, onUnauthorized });

		await client.GET('/api/me');

		expect(onUnauthorized).not.toHaveBeenCalled();
	});

	it('leaves successful responses alone', async () => {
		const { fetch, calls } = fakeFetch(() => json([]));
		const onUnauthorized = vi.fn();
		const client = createApi({ fetch, onUnauthorized });

		const { data } = await client.GET('/api/feed', { params: { query: { limit: 10 } } });

		expect(data).toEqual([]);
		expect(calls).toEqual([{ method: 'GET', path: '/api/feed?limit=10', body: undefined }]);
		expect(onUnauthorized).not.toHaveBeenCalled();
	});
});

describe('default api instance', () => {
	beforeEach(() => vi.mocked(goto).mockClear());

	it('navigates to /login on a 401', async () => {
		const { fetch } = fakeFetch(unauthorized);

		await api.POST('/api/fetch', { fetch });

		expect(goto).toHaveBeenCalledWith('/login');
	});

	it('does not navigate on a failed login', async () => {
		const { fetch } = fakeFetch(unauthorized);

		await api.POST('/api/auth/login', { body: { username: 'a', password: 'b' }, fetch });

		expect(goto).not.toHaveBeenCalled();
	});
});
