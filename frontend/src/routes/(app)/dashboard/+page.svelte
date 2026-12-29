<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { api, errorText } from '#lib/api/client.ts';
	import type { Connector, FeedItem } from '#lib/api/types.ts';
	import AddConnector from '#lib/components/AddConnector.svelte';
	import ClustersPanel from '#lib/components/ClustersPanel.svelte';
	import ConnectorCard from '#lib/components/ConnectorCard.svelte';
	import DensityToggle from '#lib/components/DensityToggle.svelte';
	import type { Density } from '#lib/density.ts';
	import FeedList from '#lib/components/FeedList.svelte';
	import DigestPanel from '#lib/components/DigestPanel.svelte';
	import DiscoverPanel from '#lib/components/DiscoverPanel.svelte';
	import FetchButton from '#lib/components/FetchButton.svelte';
	import OpmlPanel from '#lib/components/OpmlPanel.svelte';
	import RulesPanel from '#lib/components/RulesPanel.svelte';
	import TokenPanel from '#lib/components/TokenPanel.svelte';
	import { session } from '#lib/session.svelte.ts';

	let connectors = $state<Connector[]>([]);
	let items = $state<FeedItem[]>([]);
	let error = $state('');
	let query = $state('');
	let unreadOnly = $state(false);
	let savedOnly = $state(false);
	let sort = $state<'new' | 'score' | 'taste'>('new');
	let semantic = $state(false);
	let density = $state<Density>('classic');
	let sourceFilter = $state('');
	const PAGE = 50;

	async function loadConnectors() {
		const { data, error: failure } = await api.GET('/api/connectors');
		if (data) connectors = data;
		else error = errorText(failure, 'Could not load connectors');
	}

	async function loadFeed(offset = 0) {
		const { data, error: failure } = await api.GET('/api/feed', {
			params: {
				query: {
					limit: PAGE,
					offset,
					q: query.trim() || undefined,
					source: sourceFilter || undefined,
					unread: unreadOnly || undefined,
					saved: savedOnly || undefined,
					sort,
					mode: semantic ? 'semantic' : undefined
				}
			}
		});
		if (data) items = offset === 0 ? data : [...items, ...data];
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

<h1>Dashboard: {session.user?.username}</h1>
<button type="button" onclick={logout}>Log out</button>
{#if error}<p class="error" role="alert">{error}</p>{/if}

<h2>Your connectors</h2>
{#each connectors as connector (connector.connector_id)}
	<ConnectorCard {connector} onupdated={() => loadFeed()} ondeleted={loadConnectors} />
{/each}
<AddConnector {connectors} oncreated={loadConnectors} />
<OpmlPanel onimported={loadConnectors} />
<DiscoverPanel onadded={loadConnectors} />
<RulesPanel onchanged={() => loadFeed()} />
<TokenPanel />

<DigestPanel />
<ClustersPanel />

<h2>Aggregated feed</h2>
<FetchButton onfetched={() => loadFeed()} />
<p>
	<label>Search <input type="search" bind:value={query} oninput={() => loadFeed()} /></label>
	<label>
		<input type="checkbox" bind:checked={unreadOnly} onchange={() => loadFeed()} /> unread
	</label>
	<label>
		<input type="checkbox" bind:checked={savedOnly} onchange={() => loadFeed()} /> saved
	</label>
	<label>
		sort
		<select bind:value={sort} onchange={() => loadFeed()}>
			<option value="new">newest</option>
			<option value="score">score</option>
			<option value="taste">for you</option>
		</select>
	</label>
	<label>
		<input type="checkbox" bind:checked={semantic} onchange={() => loadFeed()} /> semantic
	</label>
	<span class="meta">keys: j/k move, o open, r read, s save, h hide</span>
</p>
<p>
	<DensityToggle onchange={(next) => (density = next)} />
	{#if sourceFilter}
		<button
			type="button"
			onclick={() => {
				sourceFilter = '';
				void loadFeed();
			}}
		>
			Only {sourceFilter} (clear)
		</button>
	{/if}
</p>
<FeedList
	{items}
	{density}
	onchanged={() => loadFeed()}
	onsource={(sourceId) => {
		sourceFilter = sourceId;
		void loadFeed();
	}}
/>
{#if items.length >= PAGE}
	<button type="button" onclick={() => loadFeed(items.length)}>Load more</button>
{/if}
