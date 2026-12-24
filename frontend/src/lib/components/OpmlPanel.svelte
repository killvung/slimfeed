<script lang="ts">
	import { api as defaultApi, errorText, type Api } from '#lib/api/client.ts';

	interface Props {
		api?: Api;
		onimported?: () => void;
	}

	let { api = defaultApi, onimported }: Props = $props();

	let opml = $state('');
	let busy = $state(false);
	let error = $state('');
	let result = $state('');

	async function importOpml() {
		busy = true;
		error = '';
		result = '';
		try {
			const { data, error: failure } = await api.POST('/api/connectors/import/opml', {
				body: { opml }
			});
			if (!data) {
				error = errorText(failure, 'Import failed');
				return;
			}
			result = `${data.created} added, ${data.skipped} skipped, ${data.invalid} invalid`;
			opml = '';
			onimported?.();
		} catch {
			error = 'Network error';
		} finally {
			busy = false;
		}
	}
</script>

<div class="card">
	<strong>OPML</strong>
	<p class="meta">
		Paste a subscription list from another reader to import it as RSS sources, or
		<a href="/api/connectors/export/opml">export yours</a>.
	</p>
	<p>
		<label>
			OPML<br />
			<textarea rows="4" bind:value={opml}></textarea>
		</label>
	</p>
	<button type="button" disabled={busy || !opml.trim()} onclick={importOpml}>Import OPML</button>
	{#if result}<span class="meta" role="status">{result}</span>{/if}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</div>
