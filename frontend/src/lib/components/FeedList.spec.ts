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

	it('shows source chip, author, relative time and score in the meta line', () => {
		const twoHoursAgo = Math.floor(Date.now() / 1000) - 2 * 3600;
		render(FeedList, {
			items: [item({ source_id: 'reddit', author: 'alice', published_at: twoHoursAgo, score: 42 })]
		});

		expect(screen.getByRole('button', { name: 'Filter to reddit' })).toHaveTextContent('reddit');
		expect(screen.getByText(/alice/)).toBeInTheDocument();
		const time = screen.getByText('2h ago');
		expect(time).toHaveAttribute('title', expect.stringContaining('UTC'));
		expect(screen.getByText('score 42')).toBeInTheDocument();
	});

	it('omits score and thumbnail when the source provides none', () => {
		const { container } = render(FeedList, {
			items: [item({ title: 'Plain', score: null, thumbnail_url: null })]
		});

		expect(screen.queryByText(/score/)).toBeNull();
		expect(container.querySelector('img')).toBeNull();
	});

	it('shows the description as the plain-text excerpt, not the body', () => {
		const { container } = render(FeedList, {
			items: [item({ description: 'A <b>short</b> teaser', body: 'Full body' })]
		});

		const excerpt = screen.getByText('A <b>short</b> teaser');
		expect(excerpt).toHaveClass('excerpt');
		expect(container.querySelector('b')).toBeNull();
		expect(screen.queryByText('Full body')).toBeNull();
	});

	it('renders no excerpt paragraph when there is none', () => {
		const { container } = render(FeedList, { items: [item({ description: null })] });

		expect(container.querySelector('.excerpt')).toBeNull();
	});

	it('truncates long bodies to 280 characters', () => {
		const body = 'x'.repeat(400);
		render(FeedList, { items: [item({ body })] });

		const shown = screen.getByText(/^x+/).textContent ?? '';
		expect(shown.replace(/[^x]/g, '')).toHaveLength(280);
	});

	it('shows an empty state', () => {
		render(FeedList, { items: [] });

		expect(screen.getByText('No items yet. Press Fetch now.')).toBeInTheDocument();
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

describe('FeedList Classic density (default)', () => {
	it('orders meta, title, excerpt, also-in, actions', () => {
		const { container } = render(FeedList, {
			items: [
				item({
					title: 'Story title',
					url: 'https://x.example/story',
					description: 'The excerpt text',
					also_in: ['lemmy'],
					discussion_url: 'https://news.ycombinator.com/item?id=1'
				})
			]
		});

		const row = container.querySelector('.feed-row');
		expect(row).toHaveClass('density-classic');
		const order = ['.meta-line', '.row-title', '.excerpt', '.also-in', '.action-row'].map((sel) =>
			row?.querySelector(sel)
		);
		for (const el of order) expect(el).not.toBeNull();
		for (let i = 0; i + 1 < order.length; i++) {
			expect(
				order[i]!.compareDocumentPosition(order[i + 1]!) & Node.DOCUMENT_POSITION_FOLLOWING
			).toBeTruthy();
		}
	});

	it('clamps the excerpt to two lines', () => {
		render(FeedList, { items: [item({ description: 'long '.repeat(60) })] });
		expect(screen.getByText(/long long/)).toHaveClass('excerpt');
	});

	it('dims read items', () => {
		const { container } = render(FeedList, { items: [item({ read_at: 1796119200 })] });
		expect(container.querySelector('.feed-row')).toHaveClass('read');
	});

	it('source chip click reports the source for solo-filtering', async () => {
		const onsource = vi.fn();
		render(FeedList, { items: [item({ source_id: 'lemmy' })], onsource });
		await fireEvent.click(screen.getByRole('button', { name: 'Filter to lemmy' }));
		expect(onsource).toHaveBeenCalledWith('lemmy');
	});
});

describe('FeedList Compact and Card densities', () => {
	it('compact is one line: meta and title only', () => {
		const { container } = render(FeedList, {
			items: [
				item({
					title: 'Compact story',
					description: 'Hidden excerpt',
					thumbnail_url: 'https://t.example/thumb.jpg'
				})
			],
			density: 'compact'
		});

		expect(container.querySelector('.feed-row')).toHaveClass('density-compact');
		expect(screen.getByText('Compact story')).toBeInTheDocument();
		expect(screen.queryByText('Hidden excerpt')).toBeNull();
		expect(container.querySelector('img')).toBeNull();
		expect(screen.queryByRole('button', { name: /save/i })).toBeNull();
	});

	it('card shows the larger thumbnail treatment', () => {
		const { container } = render(FeedList, {
			items: [item({ title: 'Card story', thumbnail_url: 'https://t.example/big.jpg' })],
			density: 'card'
		});

		expect(container.querySelector('.feed-row')).toHaveClass('density-card');
		expect(screen.getByRole('img')).toHaveClass('thumb-large');
	});
});
