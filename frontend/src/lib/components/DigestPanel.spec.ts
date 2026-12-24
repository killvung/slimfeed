import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import DigestPanel from './DigestPanel.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

describe('DigestPanel', () => {
	it('shows top items from the digest endpoint', async () => {
		const backend = fakeFetch(() =>
			json({
				generated_at: 1796119200,
				items: [
					{
						source_id: 'hackernews',
						external_id: '1',
						title: 'Top story',
						url: 'https://x.example/1',
						author: null,
						body: null,
						description: null,
						published_at: null,
						fetched_at: 1796119200,
						score: 99,
						read_at: null,
						saved: false,
						hidden: false,
						discussion_url: null,
						also_in: [],
						thumbnail_url: null
					}
				]
			})
		);
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(DigestPanel, { api });
		expect(await screen.findByText('Top story')).toBeInTheDocument();
		expect(backend.calls[0].path).toContain('/api/digest');
	});
});
