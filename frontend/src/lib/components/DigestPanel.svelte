<script lang="ts">
	import { onMount } from 'svelte';
	import { api as defaultApi, type Api } from '#lib/api/client.ts';
	import type { FeedItem } from '#lib/api/types.ts';

	interface Props {
		api?: Api;
	}

	let { api = defaultApi }: Props = $props();
	let items = $state<FeedItem[]>([]);

	onMount(async () => {
		const { data } = await api.GET('/api/digest', { params: { query: { hours: 24 } } });
		if (data) items = data.items;
	});
</script>

{#if items.length > 0}
	<div class="card">
		<strong>Digest: top of the last 24 hours</strong>
		<ol>
			{#each items as item (item.source_id + ':' + item.external_id)}
				<li>
					{#if item.url}
						<a href={item.url} rel="noopener noreferrer">{item.title}</a>
					{:else}
						{item.title}
					{/if}
					<span class="meta">
						[{item.source_id}]{item.score !== null ? ` score ${item.score}` : ''}
					</span>
				</li>
			{/each}
		</ol>
	</div>
{/if}
