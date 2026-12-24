<script lang="ts">
	import { api as defaultApi, type Api } from '#lib/api/client.ts';
	import type { FeedItem } from '#lib/api/types.ts';

	interface Props {
		items: FeedItem[];
		api?: Api;
		onchanged?: () => void;
	}

	let { items, api = defaultApi, onchanged }: Props = $props();

	let focused = $state(0);

	async function act(item: FeedItem, body: { read?: boolean; saved?: boolean; hidden?: boolean }) {
		const { data } = await api.PATCH('/api/items/{source_id}/{external_id}', {
			params: { path: { source_id: item.source_id, external_id: item.external_id } },
			body
		});
		if (data) onchanged?.();
	}

	function onKeydown(event: KeyboardEvent) {
		const target = event.target as HTMLElement | null;
		if (target && ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName)) return;
		if (items.length === 0) return;
		const item = items[Math.min(focused, items.length - 1)];
		switch (event.key) {
			case 'j':
				focused = Math.min(focused + 1, items.length - 1);
				break;
			case 'k':
				focused = Math.max(focused - 1, 0);
				break;
			case 's':
				void act(item, { saved: !item.saved });
				break;
			case 'h':
				void act(item, { hidden: true });
				break;
			case 'r':
				void act(item, { read: item.read_at === null });
				break;
			case 'o':
				if (isWebUrl(item.url)) window.open(item.url, '_blank', 'noopener');
				break;
		}
	}

	const BODY_LIMIT = 280;

	// The API already drops non-http(s) URLs; checking again keeps a javascript: href impossible.
	function isWebUrl(url: string | null): url is string {
		return url !== null && /^https?:\/\//i.test(url.trim());
	}

	function excerpt(body: string): string {
		return Array.from(body).slice(0, BODY_LIMIT).join('');
	}

	function formatDate(epochSeconds: number): string {
		return `${new Date(epochSeconds * 1000).toISOString().slice(0, 16).replace('T', ' ')} UTC`;
	}

	function meta(item: FeedItem): string {
		return [
			`[${item.source_id}]`,
			item.author,
			item.published_at === null ? null : formatDate(item.published_at),
			item.score === null ? null : `score ${item.score}`
		]
			.filter(Boolean)
			.join(' ');
	}
</script>

<svelte:window onkeydown={onKeydown} />
{#each items as item, i (item.source_id + ':' + item.external_id)}
	<div class={['card', i === focused && 'focused', item.read_at !== null && 'read']}>
		{#if isWebUrl(item.url)}
			<a href={item.url} rel="noopener noreferrer"><strong>{item.title}</strong></a>
		{:else}
			<strong>{item.title}</strong>
		{/if}
		<div class="meta">{meta(item)}</div>
		{#if isWebUrl(item.thumbnail_url)}
			<img src={item.thumbnail_url} alt={item.title} loading="lazy" width="160" />
		{/if}
		{#if item.description}
			<p class="description">{item.description}</p>
		{/if}
		{#if item.body}
			<p>{excerpt(item.body)}</p>
		{/if}
		{#if item.also_in.length > 0}
			<div class="meta">also in {item.also_in.join(', ')}</div>
		{/if}
		<p>
			{#if isWebUrl(item.discussion_url)}
				<a href={item.discussion_url} rel="noopener noreferrer">discussion</a>
			{/if}
			<button type="button" onclick={() => act(item, { read: item.read_at === null })}>
				{item.read_at === null ? 'Mark read' : 'Mark unread'}
			</button>
			<button type="button" onclick={() => act(item, { saved: !item.saved })}>
				{item.saved ? 'Saved' : 'Save'}
			</button>
			<button type="button" onclick={() => act(item, { hidden: true })}>Hide</button>
		</p>
	</div>
{:else}
	<p>No items yet — press Fetch now.</p>
{/each}

<style>
	.focused {
		outline: 3px solid var(--accent);
		outline-offset: 2px;
	}
	.read {
		opacity: 0.65;
	}
</style>
