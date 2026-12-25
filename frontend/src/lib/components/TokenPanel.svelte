<script lang="ts">
	import { api as defaultApi, errorText, type Api } from '#lib/api/client.ts';

	interface Props {
		api?: Api;
	}

	let { api = defaultApi }: Props = $props();
	let token = $state('');
	let error = $state('');

	async function create() {
		const { data, error: failure } = await api.POST('/api/token');
		if (!data) {
			error = errorText(failure, 'Creating token failed');
			return;
		}
		token = data.token;
	}
</script>

<div class="card">
	<strong>API token</strong>
	<p class="meta">
		Subscribe to your own feed from another reader. The token is feed-only: it can read your
		outbound RSS and nothing else. Creating a new token invalidates the old one.
	</p>
	<button type="button" onclick={create}>Create token</button>
	{#if token}
		<p class="meta">Shown once. Your outbound feed:</p>
		<p><code>/api/feed.xml?token={token}</code></p>
	{/if}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</div>
