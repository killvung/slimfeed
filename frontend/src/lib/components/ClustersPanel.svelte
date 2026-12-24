<script lang="ts">
	import { onMount } from 'svelte';
	import { api as defaultApi, type Api } from '#lib/api/client.ts';
	import type { Cluster } from '#lib/api/types.ts';

	interface Props {
		api?: Api;
	}

	let { api = defaultApi }: Props = $props();
	let clusters = $state<Cluster[]>([]);

	onMount(async () => {
		const { data } = await api.GET('/api/clusters', { params: { query: { hours: 72 } } });
		if (data) clusters = data.clusters;
	});
</script>

{#if clusters.length > 0}
	<div class="card">
		<strong>Story clusters</strong>
		<p class="meta">Near-duplicate stories grouped by local embedding similarity.</p>
		{#each clusters as cluster, i (i)}
			<ul>
				{#each cluster.items as item (item.source_id + ':' + item.external_id)}
					<li>
						{#if item.url}
							<a href={item.url} rel="noopener noreferrer">{item.title}</a>
						{:else}
							{item.title}
						{/if}
						<span class="meta">[{item.source_id}]</span>
					</li>
				{/each}
			</ul>
		{/each}
	</div>
{/if}
