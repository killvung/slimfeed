<script lang="ts">
	import { onMount } from 'svelte';
	import { api } from '#lib/api/client.ts';
	import type { FeedItem } from '#lib/api/types.ts';
	import FeedList from '#lib/components/FeedList.svelte';

	let items = $state<FeedItem[]>([]);
	let hasPublic = $state(false);

	onMount(async () => {
		const { data } = await api.GET('/api/public/feed');
		if (data) {
			items = data;
			hasPublic = true;
		}
	});
</script>

<h1>slimfeed</h1>
<p>
	<a href="/dashboard">Dashboard</a> · <a href="/login">Log in</a> ·
	<a href="/register">Register</a>
</p>
{#if hasPublic}
	<FeedList {items} />
{:else}
	<p>A small self-hosted feed reader. Log in to see your feed.</p>
{/if}
