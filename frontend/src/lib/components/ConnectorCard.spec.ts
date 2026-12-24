import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import type { Connector } from '#lib/api/types.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import ConnectorCard from './ConnectorCard.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const connector: Connector = {
	connector_id: 'custom_rss',
	name: 'Custom RSS/Atom',
	category: 'news',
	engine: 'rss',
	description: 'Any RSS/Atom URL you supply in config',
	enabled: false,
	config: { url: 'https://example.com/feed.xml' },
	instance_of: null,
	last_fetch_at: null,
	last_success_at: null,
	last_error: null,
	consecutive_failures: 0,
	config_fields: [
		{
			key: 'url',
			label: 'Feed URL',
			kind: 'url',
			placeholder: 'https://example.com/feed.xml',
			help: ''
		}
	]
};

/** Renders the card against a fake backend that echoes the patch onto the connector. */
function setup(respond?: (patch: Partial<Connector>) => Partial<Connector>) {
	const backend = fakeFetch(async (req) => {
		const patch = (await req.json()) as Partial<Connector>;
		return json({ ...connector, ...patch, ...respond?.(patch) });
	});
	const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
	render(ConnectorCard, { connector, api });
	return backend;
}

describe('ConnectorCard', () => {
	it('shows name, category, engine, description and declared fields', () => {
		setup();

		expect(screen.getByText('Custom RSS/Atom')).toBeInTheDocument();
		expect(screen.getByText('[news] rss')).toBeInTheDocument();
		expect(screen.getByText('Any RSS/Atom URL you supply in config')).toBeInTheDocument();
		expect(screen.getByLabelText(/feed url/i)).toHaveValue('https://example.com/feed.xml');
	});

	it('renders no settings form for a connector without fields', () => {
		const backend = fakeFetch(() => json(connector));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(ConnectorCard, {
			connector: { ...connector, config: {}, config_fields: [] },
			api
		});

		expect(screen.queryByRole('textbox')).toBeNull();
		expect(screen.queryByRole('button', { name: /save/i })).toBeNull();
	});

	it('rejects an empty field without sending a request', async () => {
		const { fetch } = setup();

		await fireEvent.input(screen.getByLabelText(/feed url/i), { target: { value: '  ' } });
		await fireEvent.click(screen.getByRole('button', { name: /save/i }));

		expect(await screen.findByRole('alert')).toHaveTextContent(/must not be empty/i);
		expect(fetch).not.toHaveBeenCalled();
	});

	it('saves edited fields with PATCH and shows the returned config', async () => {
		const { calls } = setup(() => ({ config: { url: 'https://example.com/other.xml' } }));

		await fireEvent.input(screen.getByLabelText(/feed url/i), {
			target: { value: 'https://example.com/other.xml' }
		});
		await fireEvent.click(screen.getByRole('button', { name: /save/i }));

		await waitFor(() => expect(calls).toHaveLength(1));
		expect(calls[0]).toEqual({
			method: 'PATCH',
			path: '/api/connectors/custom_rss',
			body: { config: { url: 'https://example.com/other.xml' } }
		});
		await waitFor(() =>
			expect(screen.getByLabelText(/feed url/i)).toHaveValue('https://example.com/other.xml')
		);
		expect(screen.queryByRole('alert')).toBeNull();
	});

	it('shows the server validation error', async () => {
		const backend = fakeFetch(() => json({ error: 'Feed URL must be a valid URL' }, 400));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(ConnectorCard, { connector, api });

		await fireEvent.input(screen.getByLabelText(/feed url/i), {
			target: { value: 'not a url' }
		});
		await fireEvent.click(screen.getByRole('button', { name: /save/i }));

		expect(await screen.findByRole('alert')).toHaveTextContent('Feed URL must be a valid URL');
	});

	it('saves the enabled toggle immediately', async () => {
		const { calls } = setup();
		const checkbox = screen.getByRole('checkbox', { name: /enabled/i });
		expect(checkbox).not.toBeChecked();

		await fireEvent.click(checkbox);

		await waitFor(() => expect(calls).toHaveLength(1));
		expect(calls[0]).toEqual({
			method: 'PATCH',
			path: '/api/connectors/custom_rss',
			body: { enabled: true }
		});
		await waitFor(() => expect(checkbox).toBeChecked());
	});

	it('reverts the toggle and shows the error when saving fails', async () => {
		const backend = fakeFetch(() => json({ error: 'database is locked' }, 500));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(ConnectorCard, { connector, api });
		const checkbox = screen.getByRole('checkbox', { name: /enabled/i });

		await fireEvent.click(checkbox);

		expect(await screen.findByRole('alert')).toHaveTextContent('database is locked');
		expect(checkbox).not.toBeChecked();
	});
});

describe('ConnectorCard instances', () => {
	it('offers delete only for user-defined instances and calls DELETE', async () => {
		const backend = fakeFetch(() => new Response(null, { status: 204 }));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		const ondeleted = vi.fn();
		render(ConnectorCard, {
			connector: {
				...connector,
				connector_id: 'custom_rss-my-blog',
				name: 'My Blog',
				instance_of: 'custom_rss'
			},
			api,
			ondeleted
		});

		await fireEvent.click(screen.getByRole('button', { name: /delete/i }));

		await waitFor(() => expect(backend.calls).toHaveLength(1));
		expect(backend.calls[0]).toEqual({
			method: 'DELETE',
			path: '/api/connectors/custom_rss-my-blog',
			body: undefined
		});
		expect(ondeleted).toHaveBeenCalled();
	});

	it('shows no delete button for built-in connectors', () => {
		setup();
		expect(screen.queryByRole('button', { name: /delete/i })).toBeNull();
	});
});

describe('ConnectorCard health', () => {
	it('shows the last error and failure count', () => {
		const backend = fakeFetch(() => json(connector));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(ConnectorCard, {
			connector: {
				...connector,
				last_fetch_at: 1796119200,
				last_error: 'HTTP 403',
				consecutive_failures: 3
			},
			api
		});
		expect(screen.getByText(/last fetch failed: HTTP 403 \(3 in a row\)/)).toBeInTheDocument();
	});
});
