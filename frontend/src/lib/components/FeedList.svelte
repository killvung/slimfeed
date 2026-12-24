<script lang="ts">
	import type { FeedItem } from '#lib/api/types.ts';

	let { items }: { items: FeedItem[] } = $props();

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

{#each items as item (item.source_id + ':' + item.external_id)}
	<div class="card">
		{#if isWebUrl(item.url)}
			<a href={item.url} rel="noopener noreferrer"><strong>{item.title}</strong></a>
		{:else}
			<strong>{item.title}</strong>
		{/if}
		<div class="meta">{meta(item)}</div>
		{#if item.description}
			<p class="description">{item.description}</p>
		{/if}
		{#if item.body}
			<p>{excerpt(item.body)}</p>
		{/if}
	</div>
{:else}
	<p>No items yet — press Fetch now.</p>
{/each}
