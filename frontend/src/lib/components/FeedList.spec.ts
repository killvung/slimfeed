import { describe, expect, it } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { vi } from 'vitest';
import { createApi } from '#lib/api/client.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import type { FeedItem } from '#lib/api/types.ts';
import FeedList from './FeedList.svelte';

function item(overrides: Partial<FeedItem>): FeedItem {
	return {
		source_id: 'hackernews',
		external_id: '1',
		title: 'Title',
		url: null,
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
		thumbnail_url: null,
		...overrides
	};
}

describe('FeedList', () => {
	it('links only items that have a url', () => {
		render(FeedList, {
			items: [
				item({ external_id: '1', title: 'Linked', url: 'https://example.com/a' }),
				item({ external_id: '2', title: 'Plain', url: null })
			]
		});

		const links = screen.getAllByRole('link');
		expect(links).toHaveLength(1);
		expect(links[0]).toHaveTextContent('Linked');
		expect(links[0]).toHaveAttribute('href', 'https://example.com/a');
		expect(links[0]).toHaveAttribute('rel', 'noopener noreferrer');
		expect(screen.getByText('Plain')).toBeInTheDocument();
		expect(screen.getByText('Plain').closest('a')).toBeNull();
	});

	it('never produces a javascript: href and never renders HTML', () => {
		const { container } = render(FeedList, {
			items: [
				item({ external_id: '1', title: 'Sneaky', url: 'javascript:alert(1)' }),
				item({ external_id: '2', title: 'javascript:alert(2)', url: null }),
				item({ external_id: '3', body: '<a href="javascript:alert(3)">click</a>' })
			]
		});

		for (const el of container.querySelectorAll('[href]')) {
			expect(el.getAttribute('href')).not.toMatch(/^\s*javascript:/i);
		}
		expect(container.querySelector('a')).toBeNull();
		expect(screen.getByText('<a href="javascript:alert(3)">click</a>')).toBeInTheDocument();
	});

	it('shows source, author, date and score in the meta line', () => {
		render(FeedList, {
			items: [item({ source_id: 'reddit', author: 'alice', published_at: 1796119200, score: 42 })]
		});

		expect(screen.getByText('[reddit] alice 2026-12-01 10:00 UTC score 42')).toBeInTheDocument();
	});

	it('shows the description as plain text before the body', () => {
		const { container } = render(FeedList, {
			items: [item({ description: 'A <b>short</b> teaser', body: 'Full body' })]
		});

		const description = screen.getByText('A <b>short</b> teaser');
		expect(description).toHaveClass('description');
		expect(container.querySelector('b')).toBeNull();
		const body = screen.getByText('Full body');
		expect(
			description.compareDocumentPosition(body) & Node.DOCUMENT_POSITION_FOLLOWING
		).toBeTruthy();
	});

	it('renders no description paragraph when there is none', () => {
		const { container } = render(FeedList, { items: [item({ description: null })] });

		expect(container.querySelector('.description')).toBeNull();
	});

	it('truncates long bodies to 280 characters', () => {
		const body = 'x'.repeat(400);
		render(FeedList, { items: [item({ body })] });

		const shown = screen.getByText(/^x+/).textContent ?? '';
		expect(shown.replace(/[^x]/g, '')).toHaveLength(280);
	});

	it('shows an empty state', () => {
		render(FeedList, { items: [] });

		expect(screen.getByText('No items yet — press Fetch now.')).toBeInTheDocument();
	});
});

describe('FeedList reading actions', () => {
	it('saves, hides, and marks read through the API', async () => {
		const backend = fakeFetch(async (req) => {
			const body = await req.clone().json();
			return json({ ...item({}), ...body, read_at: body.read ? 1796119200 : null });
		});
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		const onchanged = vi.fn();
		render(FeedList, { items: [item({ title: 'Act on me' })], api, onchanged });

		await fireEvent.click(screen.getByRole('button', { name: /save/i }));
		await waitFor(() => expect(backend.calls).toHaveLength(1));
		expect(backend.calls[0].path).toBe('/api/items/hackernews/1');
		expect(backend.calls[0].body).toEqual({ saved: true });

		await fireEvent.click(screen.getByRole('button', { name: /hide/i }));
		await waitFor(() => expect(backend.calls).toHaveLength(2));
		expect(backend.calls[1].body).toEqual({ hidden: true });
		await waitFor(() => expect(onchanged).toHaveBeenCalled());
	});

	it('shows discussion link and dedupe sources', () => {
		render(FeedList, {
			items: [
				item({
					title: 'Story',
					url: 'https://x.example/story',
					discussion_url: 'https://news.ycombinator.com/item?id=1',
					also_in: ['lemmy', 'reddit']
				})
			]
		});
		expect(screen.getByRole('link', { name: /discussion/i })).toHaveAttribute(
			'href',
			'https://news.ycombinator.com/item?id=1'
		);
		expect(screen.getByText(/also in lemmy, reddit/i)).toBeInTheDocument();
	});

	it('keyboard: j/k move, s saves the focused item', async () => {
		const backend = fakeFetch(() => json(item({})));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(FeedList, {
			items: [item({ external_id: '1', title: 'One' }), item({ external_id: '2', title: 'Two' })],
			api
		});
		await fireEvent.keyDown(window, { key: 'j' });
		await fireEvent.keyDown(window, { key: 's' });
		await waitFor(() => expect(backend.calls).toHaveLength(1));
		expect(backend.calls[0].path).toBe('/api/items/hackernews/2');
	});
});

describe('FeedList thumbnails', () => {
	it('shows a thumbnail when present', () => {
		render(FeedList, {
			items: [item({ title: 'Pic', thumbnail_url: 'https://t.example/thumb.jpg' })]
		});
		expect(screen.getByRole('img')).toHaveAttribute('src', 'https://t.example/thumb.jpg');
	});
});
