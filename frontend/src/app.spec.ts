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

// WCAG 2.2 contrast (measured 2026-12-27: dark pressed pill was 2.45:1,
// dark links 1.98:1 against surrounding text with hover-only underline).
describe('app.css contrast', () => {
	const token = (block: string, name: string) =>
		block.match(new RegExp(`${name}:\\s*(#[0-9a-f]{6})`))?.[1] ?? '';
	const [light, dark] = css.split("[data-theme='dark']");
	const luminance = (hex: string) => {
		const rgb = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
		const lin = rgb.map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
		return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
	};
	const ratio = (a: string, b: string) => {
		const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
		return (hi + 0.05) / (lo + 0.05);
	};

	it.each([
		['light', light],
		['dark', dark]
	])('%s pressed pill text on accent is at least 4.5:1', (_mode, block) => {
		expect(ratio(token(block, '--accent-fg'), token(block, '--accent'))).toBeGreaterThanOrEqual(
			4.5
		);
	});

	it.each([
		['light', light],
		['dark', dark]
	])('%s links are at least 4.5:1 on bg and surface', (_mode, block) => {
		expect(ratio(token(block, '--link'), token(block, '--bg'))).toBeGreaterThanOrEqual(4.5);
		expect(ratio(token(block, '--link'), token(block, '--surface'))).toBeGreaterThanOrEqual(4.5);
	});

	it('links carry an always-on underline, not colour alone', () => {
		const linkRule = css.match(/\na \{([^}]*)\}/)?.[1] ?? '';
		expect(linkRule).toContain('text-decoration: underline');
	});
});
