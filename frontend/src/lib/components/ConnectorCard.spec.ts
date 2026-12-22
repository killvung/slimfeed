import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import type { Connector } from '#lib/api/types.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import ConnectorCard from './ConnectorCard.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const connector: Connector = {
	connector_id: 'hackernews',
	name: 'Hacker News',
	category: 'news',
	engine: 'rss',
	description: 'Front page stories',
	enabled: false,
	config: { limit: 20 }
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

async function saveConfig(text: string) {
	await fireEvent.input(screen.getByRole('textbox'), { target: { value: text } });
	await fireEvent.click(screen.getByRole('button', { name: /save/i }));
}

describe('ConnectorCard', () => {
	it('shows name, category, engine and description', () => {
		setup();

		expect(screen.getByText('Hacker News')).toBeInTheDocument();
		expect(screen.getByText('[news] rss')).toBeInTheDocument();
		expect(screen.getByText('Front page stories')).toBeInTheDocument();
		expect(screen.getByRole('textbox')).toHaveValue(JSON.stringify({ limit: 20 }, null, 2));
	});

	it('rejects invalid JSON without sending a request', async () => {
		const { fetch } = setup();

		await saveConfig('{not json');

		expect(await screen.findByRole('alert')).toHaveTextContent(/invalid json/i);
		expect(fetch).not.toHaveBeenCalled();
	});

	it.each(['[1, 2]', 'null', '"text"', '42'])('rejects non-object JSON %s', async (text) => {
		const { fetch } = setup();

		await saveConfig(text);

		expect(await screen.findByRole('alert')).toHaveTextContent(/must be a json object/i);
		expect(fetch).not.toHaveBeenCalled();
	});

	it('saves a valid config object with PATCH and shows the returned config', async () => {
		const { calls } = setup(() => ({ config: { limit: 5, normalized: true } }));

		await saveConfig('{"limit": 5}');

		await waitFor(() => expect(calls).toHaveLength(1));
		expect(calls[0]).toEqual({
			method: 'PATCH',
			path: '/api/connectors/hackernews',
			body: { config: { limit: 5 } }
		});
		await waitFor(() =>
			expect(screen.getByRole('textbox')).toHaveValue(
				JSON.stringify({ limit: 5, normalized: true }, null, 2)
			)
		);
		expect(screen.queryByRole('alert')).toBeNull();
	});

	it('saves the enabled toggle immediately', async () => {
		const { calls } = setup();
		const checkbox = screen.getByRole('checkbox', { name: /enabled/i });
		expect(checkbox).not.toBeChecked();

		await fireEvent.click(checkbox);

		await waitFor(() => expect(calls).toHaveLength(1));
		expect(calls[0]).toEqual({
			method: 'PATCH',
			path: '/api/connectors/hackernews',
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
