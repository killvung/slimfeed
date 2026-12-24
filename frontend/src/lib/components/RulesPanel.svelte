<script lang="ts">
	import { onMount } from 'svelte';
	import { api as defaultApi, errorText, type Api } from '#lib/api/client.ts';
	import type { Rule } from '#lib/api/types.ts';

	interface Props {
		api?: Api;
		onchanged?: () => void;
	}

	let { api = defaultApi, onchanged }: Props = $props();

	let rules = $state<Rule[]>([]);
	let pattern = $state('');
	let error = $state('');

	async function load() {
		const { data, error: failure } = await api.GET('/api/rules');
		if (data) rules = data;
		else error = errorText(failure, 'Could not load rules');
	}

	async function add() {
		const { data, error: failure } = await api.POST('/api/rules', {
			body: { pattern: pattern.trim(), action: 'hide' }
		});
		if (!data) {
			error = errorText(failure, 'Adding rule failed');
			return;
		}
		pattern = '';
		await load();
		onchanged?.();
	}

	async function remove(rule: Rule) {
		const { error: failure } = await api.DELETE('/api/rules/{id}', {
			params: { path: { id: rule.id } }
		});
		if (failure) {
			error = errorText(failure, 'Deleting rule failed');
			return;
		}
		await load();
		onchanged?.();
	}

	onMount(load);
</script>

<div class="card">
	<strong>Hide rules</strong>
	<p class="meta">Items whose title or author matches are hidden. Saved items survive.</p>
	{#each rules as rule (rule.id)}
		<p>
			{rule.action}: {rule.pattern}
			<button type="button" onclick={() => remove(rule)}>Delete</button>
		</p>
	{/each}
	<p>
		<label>
			Hide items matching<br />
			<input type="text" placeholder="crypto" bind:value={pattern} />
		</label>
	</p>
	<button type="button" disabled={!pattern.trim()} onclick={add}>Add rule</button>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</div>
