import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import OpmlPanel from './OpmlPanel.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

describe('OpmlPanel', () => {
	it('imports pasted OPML and reports counts', async () => {
		const backend = fakeFetch(() => json({ created: 2, skipped: 1, invalid: 0 }));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		const onimported = vi.fn();
		render(OpmlPanel, { api, onimported });

		await fireEvent.input(screen.getByLabelText(/opml/i), {
			target: { value: '<opml><body/></opml>' }
		});
		await fireEvent.click(screen.getByRole('button', { name: /import/i }));

		await waitFor(() => expect(backend.calls).toHaveLength(1));
		expect(backend.calls[0]).toEqual({
			method: 'POST',
			path: '/api/connectors/import/opml',
			body: { opml: '<opml><body/></opml>' }
		});
		expect(await screen.findByRole('status')).toHaveTextContent('2 added, 1 skipped, 0 invalid');
		await waitFor(() => expect(onimported).toHaveBeenCalled());
	});

	it('links to the export endpoint', () => {
		const backend = fakeFetch(() => json({}));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(OpmlPanel, { api });
		expect(screen.getByRole('link', { name: /export/i })).toHaveAttribute(
			'href',
			'/api/connectors/export/opml'
		);
	});
});
