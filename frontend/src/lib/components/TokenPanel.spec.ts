import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import { createApi } from '#lib/api/client.ts';
import { fakeFetch, json } from '#lib/testing/fake-fetch.ts';
import TokenPanel from './TokenPanel.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

describe('TokenPanel', () => {
	it('creates a token and shows the feed URL once', async () => {
		const backend = fakeFetch(() => json({ token: 'abc123' }, 201));
		const api = createApi({ fetch: backend.fetch, onUnauthorized: vi.fn() });
		render(TokenPanel, { api });
		await fireEvent.click(screen.getByRole('button', { name: /create token/i }));
		expect(await screen.findByText(/\/api\/feed\.xml\?token=abc123/)).toBeInTheDocument();
		expect(screen.getByText(/feed-only/i)).toBeInTheDocument();
	});
});
