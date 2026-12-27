<script lang="ts">
	import { api as defaultApi, type Api } from '#lib/api/client.ts';
	import type { FeedItem } from '#lib/api/types.ts';

	export type Density = 'compact' | 'classic' | 'card';

	interface Props {
		items: FeedItem[];
		api?: Api;
		density?: Density;
		onchanged?: () => void;
		onsource?: (sourceId: string) => void;
	}

	let { items, api = defaultApi, density = 'classic', onchanged, onsource }: Props = $props();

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

	function excerptText(item: FeedItem): string | null {
		const text = item.description ?? item.body;
		if (!text) return null;
		return Array.from(text).slice(0, BODY_LIMIT).join('');
	}

	function exactTime(epochSeconds: number): string {
		return `${new Date(epochSeconds * 1000).toISOString().slice(0, 16).replace('T', ' ')} UTC`;
	}

	function relativeTime(epochSeconds: number): string {
		const seconds = Math.max(0, Math.floor(Date.now() / 1000) - epochSeconds);
		if (seconds < 60) return 'just now';
		const minutes = Math.floor(seconds / 60);
		if (minutes < 60) return `${minutes}m ago`;
		const hours = Math.floor(minutes / 60);
		if (hours < 24) return `${hours}h ago`;
		const days = Math.floor(hours / 24);
		if (days < 30) return `${days}d ago`;
		const months = Math.floor(days / 30);
		if (months < 12) return `${months}mo ago`;
		return `${Math.floor(months / 12)}y ago`;
	}
</script>

<svelte:window onkeydown={onKeydown} />
{#each items as item, i (item.source_id + ':' + item.external_id)}
	<article
		class={[
			'card',
			'feed-row',
			`density-${density}`,
			i === focused && 'focused',
			item.read_at !== null && 'read'
		]}
	>
		<div class="row-main">
			<div class="meta meta-line">
				<button
					type="button"
					class="source-chip"
					aria-label={`Filter to ${item.source_id}`}
					onclick={() => onsource?.(item.source_id)}
				>
					{item.source_id}
				</button>
				{#if item.author}<span>{item.author}</span>{/if}
				{#if item.published_at !== null}
					<time title={exactTime(item.published_at)}>{relativeTime(item.published_at)}</time>
				{/if}
				{#if item.score !== null}<span>score {item.score}</span>{/if}
			</div>
			<div class="row-title">
				{#if isWebUrl(item.url)}
					<a href={item.url} rel="noopener noreferrer"><strong>{item.title}</strong></a>
				{:else}
					<strong>{item.title}</strong>
				{/if}
			</div>
			{#if density !== 'compact'}
				{#if excerptText(item)}
					<p class="excerpt">{excerptText(item)}</p>
				{/if}
				{#if item.also_in.length > 0}
					<div class="meta also-in">also in {item.also_in.join(', ')}</div>
				{/if}
				<div class="action-row">
					{#if isWebUrl(item.discussion_url)}
						<a class="action-link" href={item.discussion_url} rel="noopener noreferrer">
							discussion
						</a>
					{/if}
					<button type="button" onclick={() => act(item, { read: item.read_at === null })}>
						{item.read_at === null ? 'Mark read' : 'Mark unread'}
					</button>
					<button type="button" onclick={() => act(item, { saved: !item.saved })}>
						{item.saved ? 'Saved' : 'Save'}
					</button>
					<button type="button" onclick={() => act(item, { hidden: true })}>Hide</button>
				</div>
			{/if}
		</div>
		{#if density !== 'compact' && isWebUrl(item.thumbnail_url)}
			<img
				class={density === 'card' ? 'thumb thumb-large' : 'thumb'}
				src={item.thumbnail_url}
				alt={item.title}
				loading="lazy"
				width={density === 'card' ? 320 : 96}
			/>
		{/if}
	</article>
{:else}
	<p class="empty-state">No items yet. Press Fetch now.</p>
{/each}

<style>
	.feed-row {
		display: flex;
		gap: 1rem;
		align-items: flex-start;
	}

	.row-main {
		flex: 1;
		min-width: 0;
	}

	.density-compact {
		border-radius: var(--radius-compact);
		padding: 0.45rem 0.9rem;
		margin: 0.4rem 0;
		align-items: center;
	}

	.density-compact .meta-line,
	.density-compact .row-title {
		display: inline;
	}

	.density-compact .row-title {
		margin-left: 0.5rem;
	}

	.density-card {
		border-radius: var(--radius-card-density);
		flex-direction: column;
	}

	.meta-line {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.45rem;
	}

	.source-chip {
		font-size: 0.78em;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		padding: 0.12rem 0.6rem;
	}

	.row-title {
		margin-top: 0.25rem;
	}

	.row-title a {
		color: var(--fg);
	}

	.row-title a:hover {
		color: var(--link);
	}

	.excerpt {
		margin: 0.35rem 0 0;
		color: var(--meta);
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
	}

	.also-in {
		margin-top: 0.35rem;
	}

	.action-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.45rem;
		margin-top: 0.6rem;
	}

	.action-link {
		font-size: 0.9em;
		font-weight: 600;
		padding: 0.3rem 0.9rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-pill);
		background: var(--surface-alt);
		color: var(--fg);
	}

	.thumb {
		width: 96px;
		height: 72px;
		object-fit: cover;
		border-radius: var(--radius-control);
		flex-shrink: 0;
	}

	.thumb-large {
		width: 100%;
		max-width: 480px;
		height: auto;
		aspect-ratio: 16 / 9;
	}

	.focused {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}

	.read {
		opacity: 0.6;
	}

	@media (max-width: 560px) {
		.thumb {
			width: 64px;
			height: 52px;
		}
	}
</style>
