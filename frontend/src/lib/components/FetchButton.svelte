<script lang="ts">
	import { api as defaultApi, errorText, type Api } from '#lib/api/client.ts';
	import type { ConnectorFetch } from '#lib/api/types.ts';

	interface Props {
		api?: Api;
		onfetched?: () => void;
	}

	let { api = defaultApi, onfetched }: Props = $props();

	let running = $state(false);
	let results = $state<ConnectorFetch[]>([]);
	let error = $state('');

	function describe(result: ConnectorFetch): string {
		return result.error === null
			? `${result.connector_id}: ${result.inserted ?? 0} new`
			: `${result.connector_id}: error (${result.error})`;
	}

	async function run() {
		running = true;
		error = '';
		try {
			const { data, error: failure } = await api.POST('/api/fetch');
			if (!data) {
				error = errorText(failure, 'Fetch failed');
				return;
			}
			results = data.results;
			onfetched?.();
		} catch {
			error = 'Network error';
		} finally {
			running = false;
		}
	}
</script>

<button type="button" disabled={running} onclick={run}>
	{running ? 'Fetching…' : 'Fetch now'}
</button>
{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if results.length > 0}
	<ul class="meta">
		{#each results as result (result.connector_id)}
			<li>{describe(result)}</li>
		{/each}
	</ul>
{/if}
