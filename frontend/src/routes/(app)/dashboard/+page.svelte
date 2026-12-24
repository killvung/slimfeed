<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { api, errorText } from '#lib/api/client.ts';
	import type { Connector, FeedItem } from '#lib/api/types.ts';
	import AddConnector from '#lib/components/AddConnector.svelte';
	import ConnectorCard from '#lib/components/ConnectorCard.svelte';
	import FeedList from '#lib/components/FeedList.svelte';
	import DiscoverPanel from '#lib/components/DiscoverPanel.svelte';
	import FetchButton from '#lib/components/FetchButton.svelte';
	import OpmlPanel from '#lib/components/OpmlPanel.svelte';
	import { session } from '#lib/session.svelte.ts';

	let connectors = $state<Connector[]>([]);
	let items = $state<FeedItem[]>([]);
	let error = $state('');

	async function loadConnectors() {
		const { data, error: failure } = await api.GET('/api/connectors');
		if (data) connectors = data;
		else error = errorText(failure, 'Could not load connectors');
	}

	async function loadFeed() {
		const { data, error: failure } = await api.GET('/api/feed');
		if (data) items = data;
		else error = errorText(failure, 'Could not load the feed');
	}

	async function logout() {
		await api.POST('/api/auth/logout');
		session.user = null;
		await goto('/login');
	}

	onMount(() => {
		void loadConnectors();
		void loadFeed();
	});
</script>

<h1>Dashboard — {session.user?.username}</h1>
<button type="button" onclick={logout}>Log out</button>
{#if error}<p class="error" role="alert">{error}</p>{/if}

<h2>Your connectors</h2>
{#each connectors as connector (connector.connector_id)}
	<ConnectorCard {connector} onupdated={loadFeed} ondeleted={loadConnectors} />
{/each}
<AddConnector {connectors} oncreated={loadConnectors} />
<OpmlPanel onimported={loadConnectors} />
<DiscoverPanel onadded={loadConnectors} />

<h2>Aggregated feed</h2>
<FetchButton onfetched={loadFeed} />
<FeedList {items} />
