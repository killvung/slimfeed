import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import DensityToggle from './DensityToggle.svelte';

describe('DensityToggle', () => {
	it('defaults to Classic and marks it pressed', () => {
		localStorage.clear();
		render(DensityToggle, { onchange: vi.fn() });

		expect(screen.getByRole('button', { name: 'Classic' })).toHaveAttribute('aria-pressed', 'true');
		expect(screen.getByRole('button', { name: 'Compact' })).toHaveAttribute(
			'aria-pressed',
			'false'
		);
		expect(screen.getByRole('button', { name: 'Card' })).toHaveAttribute('aria-pressed', 'false');
	});

	it('reports and persists the chosen density', async () => {
		localStorage.clear();
		const onchange = vi.fn();
		render(DensityToggle, { onchange });

		await fireEvent.click(screen.getByRole('button', { name: 'Compact' }));

		expect(onchange).toHaveBeenCalledWith('compact');
		expect(localStorage.getItem('slimfeed-density')).toBe('compact');
		expect(screen.getByRole('button', { name: 'Compact' })).toHaveAttribute('aria-pressed', 'true');
	});

	it('restores the persisted density on mount', async () => {
		localStorage.setItem('slimfeed-density', 'card');
		const onchange = vi.fn();
		render(DensityToggle, { onchange });

		expect(screen.getByRole('button', { name: 'Card' })).toHaveAttribute('aria-pressed', 'true');
		expect(onchange).toHaveBeenCalledWith('card');
	});

	it('ignores an unknown persisted value', () => {
		localStorage.setItem('slimfeed-density', 'cozy');
		render(DensityToggle, { onchange: vi.fn() });

		expect(screen.getByRole('button', { name: 'Classic' })).toHaveAttribute('aria-pressed', 'true');
	});
});
