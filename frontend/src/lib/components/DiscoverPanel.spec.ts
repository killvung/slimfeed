import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import DiscoverPanel from './DiscoverPanel.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

describe('DiscoverPanel', () => {
	it('discovers feeds, previews one, and adds it', async () => {
		const backend = fakeFetch(async (req) => {
			const path = new URL(req.url).pathname;
			if (path === '/api/discover') {
				return json({
					candidates: [{ url: 'https://blog.example/feed.xml', title: 'Blog RSS', kind: 'rss' }]
				});
			}
			if (path === '/api/discover/preview') {
				return json({ items: [{ title: 'First post', url: 'https://blog.example/1' }] });
			}
			return json({ connector_id: 'custom_rss-blog-rss' }, 201);
		});
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		const onadded = vi.fn();
		render(DiscoverPanel, { api, onadded });

		await fireEvent.input(screen.getByLabelText(/website/i), {
			target: { value: 'https://blog.example' }
		});
		await fireEvent.click(screen.getByRole('button', { name: /find feeds/i }));

		expect(await screen.findByText('Blog RSS')).toBeInTheDocument();
		await fireEvent.click(screen.getByRole('button', { name: /preview/i }));
		expect(await screen.findByText('First post')).toBeInTheDocument();

		await fireEvent.click(screen.getByRole('button', { name: /add/i }));
		await waitFor(() => expect(backend.calls).toHaveLength(3));
		expect(backend.calls[2]).toEqual({
			method: 'POST',
			path: '/api/connectors',
			body: {
				connector_id: 'custom_rss',
				name: 'Blog RSS',
				config: { url: 'https://blog.example/feed.xml' }
			}
		});
		await waitFor(() => expect(onadded).toHaveBeenCalled());
	});
});
