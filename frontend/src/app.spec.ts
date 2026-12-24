import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';

const css = readFileSync('src/app.css', 'utf8');

// Snug Rounded design tokens (chosen from the cozy variants prototype).
describe('app.css snug theme', () => {
	it('uses the warm cream palette with espresso text', () => {
		expect(css).toContain('--bg: #fff8f0');
		expect(css).toContain('--fg: #3d3028');
		expect(css).toContain('--accent:');
		expect(css).toContain('--sage:');
		expect(css).toContain('--blush:');
	});

	it('rounds cards like pillows and buttons like pills', () => {
		expect(css).toMatch(/--radius-card:\s*2[0-9]px/);
		expect(css).toContain('--radius-pill: 999px');
	});

	it('has a warm dark variant, not a gray one', () => {
		const dark = css.split("[data-theme='dark']")[1] ?? '';
		expect(dark).toContain('--bg: #2b211c');
	});

	it('respects reduced motion', () => {
		expect(css).toContain('prefers-reduced-motion');
	});
});
