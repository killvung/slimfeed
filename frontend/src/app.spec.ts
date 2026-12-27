import { describe, expect, it } from 'vitest';
import { existsSync, readFileSync } from 'node:fs';

const css = readFileSync('src/app.css', 'utf8');

// Utilitarian Rounded design tokens (Slice I, judged in the Classic
// density prototype). Replaces the Snug Rounded cozy theme.
describe('app.css utilitarian rounded theme', () => {
	it('uses a white background, near-black text, gray meta, blue links', () => {
		expect(css).toContain('--bg: #ffffff');
		expect(css).toContain('--fg: #1a1a1b');
		expect(css).toContain('--meta: #6b7280');
		expect(css).toContain('--link: #2563eb');
		expect(css).toContain('--border: #e5e7eb');
	});

	it('has no cozy palette left', () => {
		expect(css).not.toContain('#fff8f0');
		expect(css).not.toContain('--sage');
		expect(css).not.toContain('--blush');
		expect(css).not.toContain('--lavender');
	});

	it('rounds rows 18px, controls 12px, chips and buttons pill', () => {
		expect(css).toContain('--radius-card: 18px');
		expect(css).toContain('--radius-compact: 12px');
		expect(css).toContain('--radius-card-density: 20px');
		expect(css).toContain('--radius-control: 12px');
		expect(css).toContain('--radius-pill: 999px');
	});

	it('uses the system sans stack and bundles no font', () => {
		expect(css).not.toContain('@font-face');
		expect(css).not.toMatch(/nunito/i);
		expect(css).toContain('-apple-system');
		expect(css).toContain("'Segoe UI'");
		expect(existsSync('static/fonts/nunito-var-latin.woff2')).toBe(false);
	});

	it('has a neutral dark variant with the same geometry', () => {
		const dark = css.split("[data-theme='dark']")[1] ?? '';
		expect(dark).toContain('--bg: #111318');
		expect(dark).toContain('--surface: #1a1d23');
		expect(dark).toContain('--fg: #e5e7eb');
	});

	it('respects reduced motion', () => {
		expect(css).toContain('prefers-reduced-motion');
	});
});
