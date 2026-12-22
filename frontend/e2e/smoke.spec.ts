import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { expect, test } from '@playwright/test';

const FEED = `<rss><channel>
<item><title>Smoke item</title><link>https://smoke.example/1</link></item>
<item><title>Script item</title><link>javascript:alert(document.cookie)</link></item>
</channel></rss>`;

let feedServer: Server;
let feedUrl: string;

test.beforeAll(async () => {
	feedServer = createServer((_req, res) => {
		res.writeHead(200, { 'content-type': 'application/rss+xml' });
		res.end(FEED);
	});
	await new Promise<void>((resolve) => feedServer.listen(0, '127.0.0.1', resolve));
	feedUrl = `http://127.0.0.1:${(feedServer.address() as AddressInfo).port}/feed.xml`;
});

test.afterAll(() => {
	feedServer.close();
});

test('register, configure a connector, fetch, read the feed, log out', async ({ page }) => {
	const username = `smoke${Date.now()}`;

	await page.goto('/');
	await expect(page).toHaveURL(/\/login$/);

	await page.getByRole('link', { name: 'Register' }).click();
	// Both auth pages have the same fields; filling before navigation ends hits the login form.
	await expect(page.getByRole('heading', { name: 'Register' })).toBeVisible();
	await page.getByLabel('Username').fill(username);
	await page.getByLabel('Password').fill('secret123');
	await page.getByRole('button', { name: 'Register' }).click();
	await expect(page).toHaveURL(/\/dashboard$/);
	await expect(page.getByRole('heading', { level: 1 })).toHaveText(`Dashboard — ${username}`);

	// Keep the fetch offline: switch off the connectors enabled by default.
	const enabled = page.getByRole('checkbox', { checked: true });
	const saving = page.getByRole('checkbox', { disabled: true });
	await expect(enabled.first()).toBeVisible();
	for (let left = await enabled.count(); left > 0; left--) {
		await enabled.first().uncheck();
		await expect(enabled).toHaveCount(left - 1);
		await expect(saving).toHaveCount(0);
	}

	const card = page.locator('.card').filter({ hasText: 'Custom RSS/Atom' });
	await card.getByRole('textbox').fill('not json');
	await card.getByRole('button', { name: 'Save config' }).click();
	await expect(card.getByRole('alert')).toContainText('Invalid JSON');

	await card.getByRole('textbox').fill(JSON.stringify({ url: feedUrl }));
	await card.getByRole('button', { name: 'Save config' }).click();
	await expect(card.getByRole('status')).toHaveText('Saved');
	await card.getByRole('checkbox').check();
	await expect(card.getByRole('checkbox')).toBeEnabled();

	await page.getByRole('button', { name: 'Fetch now' }).click();
	await expect(page.getByText('custom_rss: 2 new')).toBeVisible();
	await expect(page.getByRole('link', { name: 'Smoke item' })).toHaveAttribute(
		'href',
		'https://smoke.example/1'
	);
	await expect(page.getByText('Script item')).toBeVisible();
	await expect(page.getByRole('link', { name: 'Script item' })).toHaveCount(0);

	await page.reload();
	await expect(page.getByRole('link', { name: 'Smoke item' })).toBeVisible();

	await page.getByRole('button', { name: 'Log out' }).click();
	await expect(page).toHaveURL(/\/login$/);
	await page.goto('/dashboard');
	await expect(page).toHaveURL(/\/login$/);
});
