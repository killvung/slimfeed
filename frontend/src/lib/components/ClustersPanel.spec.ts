import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import ClustersPanel from './ClustersPanel.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const item = (title: string) => ({
	source_id: 'custom_rss',
	external_id: title,
	title,
	url: 'https://x.example/1',
	author: null,
	body: null,
	description: null,
	published_at: null,
	fetched_at: 1796119200,
	score: null,
	read_at: null,
	saved: false,
	hidden: false,
	discussion_url: null,
	also_in: [],
	thumbnail_url: null
});

describe('ClustersPanel', () => {
	it('shows grouped similar stories', async () => {
		const backend = fakeFetch(() =>
			json({ clusters: [{ items: [item('Rust async patterns'), item('Async Rust patterns')] }] })
		);
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(ClustersPanel, { api });
		expect(await screen.findByText('Rust async patterns')).toBeInTheDocument();
		expect(screen.getByText('Async Rust patterns')).toBeInTheDocument();
	});
});
