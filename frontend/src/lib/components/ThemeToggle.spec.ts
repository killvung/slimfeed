import { describe, expect, it } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import ThemeToggle from './ThemeToggle.svelte';

describe('ThemeToggle', () => {
	it('toggles data-theme on the document and persists it', async () => {
		localStorage.clear();
		delete document.documentElement.dataset.theme;
		render(ThemeToggle);
		await fireEvent.click(screen.getByRole('button', { name: /dark/i }));
		expect(document.documentElement.dataset.theme).toBe('dark');
		expect(localStorage.getItem('slimfeed-theme')).toBe('dark');
		await fireEvent.click(screen.getByRole('button', { name: /light/i }));
		expect(document.documentElement.dataset.theme).toBe('light');
	});
});
