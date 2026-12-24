import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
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
