import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import FetchButton from './FetchButton.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

describe('FetchButton', () => {
	it('shows a loading state, then per-connector results, then calls onfetched', async () => {
		let respond: ((res: Response) => void) | undefined;
		const backend = fakeFetch(() => new Promise<Response>((resolve) => (respond = resolve)));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		const onfetched = vi.fn();
		render(FetchButton, { api, onfetched });
		const button = screen.getByRole('button', { name: /fetch now/i });

		await fireEvent.click(button);

		await waitFor(() => expect(respond).toBeDefined());
		expect(button).toBeDisabled();
		expect(button).toHaveTextContent(/fetching/i);
		expect(onfetched).not.toHaveBeenCalled();
		expect(backend.calls).toEqual([{ method: 'POST', path: '/api/fetch', body: undefined }]);

		respond!(
			json({
				results: [
					{ connector_id: 'hackernews', inserted: 20, error: null },
					{ connector_id: 'reddit', inserted: null, error: 'HTTP 403' }
				],
				summary: 'hackernews:20 reddit:ERROR HTTP 403'
			})
		);

		expect(await screen.findByText(/hackernews: 20 new/)).toBeInTheDocument();
		expect(screen.getByText(/reddit: error/)).toBeInTheDocument();
		await waitFor(() => expect(onfetched).toHaveBeenCalledOnce());
		expect(button).toBeEnabled();
		expect(button).toHaveTextContent(/fetch now/i);
	});

	it('shows an error and does not call onfetched when the request fails', async () => {
		const backend = fakeFetch(() => json({ error: 'boom' }, 500));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		const onfetched = vi.fn();
		render(FetchButton, { api, onfetched });

		await fireEvent.click(screen.getByRole('button', { name: /fetch now/i }));

		expect(await screen.findByRole('alert')).toHaveTextContent('boom');
		expect(onfetched).not.toHaveBeenCalled();
		expect(screen.getByRole('button', { name: /fetch now/i })).toBeEnabled();
	});
});
