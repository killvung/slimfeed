<script lang="ts">
	import { api as defaultApi, errorText, type Api } from '#lib/api/client.ts';
	import type { FeedCandidate, PreviewItem } from '#lib/api/types.ts';

	interface Props {
		api?: Api;
		onadded?: () => void;
	}

	let { api = defaultApi, onadded }: Props = $props();

	let site = $state('');
	let candidates = $state<FeedCandidate[]>([]);
	let previews = $state<Record<string, PreviewItem[]>>({});
	let busy = $state(false);
	let error = $state('');

	async function find() {
		busy = true;
		error = '';
		candidates = [];
		previews = {};
		try {
			const { data, error: failure } = await api.POST('/api/discover', {
				body: { url: site.trim() }
			});
			if (!data) {
				error = errorText(failure, 'Discovery failed');
				return;
			}
			candidates = data.candidates;
			if (candidates.length === 0) error = 'No feeds found on that page';
		} catch {
			error = 'Network error';
		} finally {
			busy = false;
		}
	}

	async function preview(candidate: FeedCandidate) {
		const { data, error: failure } = await api.POST('/api/discover/preview', {
			body: { url: candidate.url }
		});
		if (!data) {
			error = errorText(failure, 'Preview failed');
			return;
		}
		previews = { ...previews, [candidate.url]: data.items };
	}

	async function add(candidate: FeedCandidate) {
		const { data, error: failure } = await api.POST('/api/connectors', {
			body: {
				connector_id: 'custom_rss',
				name: candidate.title ?? candidate.url,
				config: { url: candidate.url }
			}
		});
		if (!data) {
			error = errorText(failure, 'Adding failed');
			return;
		}
		onadded?.();
	}
</script>

<div class="card">
	<strong>Find a feed</strong>
	<p>
		<label>
			Website URL<br />
			<input type="url" placeholder="https://blog.example" bind:value={site} />
		</label>
	</p>
	<button type="button" disabled={busy || !site.trim()} onclick={find}>Find feeds</button>
	{#each candidates as candidate (candidate.url)}
		<p>
			<strong>{candidate.title ?? candidate.url}</strong>
			<span class="meta">[{candidate.kind}] {candidate.url}</span><br />
			<button type="button" onclick={() => preview(candidate)}>Preview</button>
			<button type="button" onclick={() => add(candidate)}>Add</button>
		</p>
		{#if previews[candidate.url]}
			<ul>
				{#each previews[candidate.url] as item (item.title)}
					<li>{item.title}</li>
				{/each}
			</ul>
		{/if}
	{/each}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</div>
