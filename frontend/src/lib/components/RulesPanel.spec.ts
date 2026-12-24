import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import RulesPanel from './RulesPanel.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

describe('RulesPanel', () => {
	it('lists, adds, and deletes hide rules', async () => {
		let rules = [{ id: 1, pattern: 'crypto', action: 'hide' }];
		const backend = fakeFetch(async (req) => {
			const path = new URL(req.url).pathname;
			if (req.method === 'GET') return json(rules);
			if (req.method === 'POST') {
				const body = await req.clone().json();
				const rule = { id: 2, ...body };
				rules = [...rules, rule];
				return json(rule, 201);
			}
			rules = rules.filter((r) => !path.endsWith(`/${r.id}`));
			return new Response(null, { status: 204 });
		});
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		const onchanged = vi.fn();
		render(RulesPanel, { api, onchanged });

		expect(await screen.findByText(/crypto/)).toBeInTheDocument();
		await fireEvent.input(screen.getByLabelText(/hide items matching/i), {
			target: { value: 'generics' }
		});
		await fireEvent.click(screen.getByRole('button', { name: /add rule/i }));
		expect(await screen.findByText(/generics/)).toBeInTheDocument();
		expect(backend.calls.find((c) => c.method === 'POST')?.body).toEqual({
			pattern: 'generics',
			action: 'hide'
		});

		const deletes = screen.getAllByRole('button', { name: /delete/i });
		await fireEvent.click(deletes[0]);
		await waitFor(() => expect(screen.queryByText(/crypto/)).toBeNull());
		expect(onchanged).toHaveBeenCalled();
	});
});
