import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import type { Connector } from '#lib/api/types.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import AddConnector from './AddConnector.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const rss: Connector = {
	connector_id: 'custom_rss',
	name: 'Custom RSS/Atom',
	category: 'news',
	engine: 'rss',
	description: 'Any RSS/Atom URL',
	enabled: false,
	config: { url: 'https://example.com/feed.xml' },
	instance_of: null,
	last_fetch_at: null,
	last_success_at: null,
	last_error: null,
	consecutive_failures: 0,
	config_fields: [
		{ key: 'url', label: 'Feed URL', kind: 'url', placeholder: 'https://…', help: '' }
	]
};

const hn: Connector = {
	...rss,
	connector_id: 'hackernews',
	name: 'Hacker News',
	engine: 'hn',
	config: {},
	config_fields: []
};

describe('AddConnector', () => {
	it('creates an instance of a connector with settings', async () => {
		const created = {
			...rss,
			connector_id: 'custom_rss-my-blog',
			name: 'My Blog',
			instance_of: 'custom_rss'
		};
		const backend = fakeFetch(() => json(created, 201));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		const oncreated = vi.fn();
		render(AddConnector, { connectors: [rss, hn], api, oncreated });

		// Only connectors with settings can be instanced.
		const select = screen.getByLabelText(/connector/i);
		expect(screen.queryByRole('option', { name: 'Hacker News' })).toBeNull();

		await fireEvent.input(screen.getByLabelText(/name/i), { target: { value: 'My Blog' } });
		await fireEvent.input(screen.getByLabelText(/feed url/i), {
			target: { value: 'https://blog.example/feed.xml' }
		});
		await fireEvent.click(screen.getByRole('button', { name: /add/i }));

		await waitFor(() => expect(backend.calls).toHaveLength(1));
		expect(backend.calls[0]).toEqual({
			method: 'POST',
			path: '/api/connectors',
			body: {
				connector_id: 'custom_rss',
				name: 'My Blog',
				config: { url: 'https://blog.example/feed.xml' }
			}
		});
		await waitFor(() => expect(oncreated).toHaveBeenCalled());
		expect(select).toBeInTheDocument();
	});

	it('shows the server error', async () => {
		const backend = fakeFetch(() => json({ error: 'Feed URL must be a valid URL' }, 400));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(AddConnector, { connectors: [rss], api });

		await fireEvent.input(screen.getByLabelText(/name/i), { target: { value: 'X' } });
		await fireEvent.input(screen.getByLabelText(/feed url/i), { target: { value: 'nope' } });
		await fireEvent.click(screen.getByRole('button', { name: /add/i }));

		expect(await screen.findByRole('alert')).toHaveTextContent('must be a valid URL');
	});
});
