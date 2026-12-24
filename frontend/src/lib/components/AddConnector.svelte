<script lang="ts">
	import { api as defaultApi, errorText, type Api } from '#lib/api/client.ts';
	import type { Connector } from '#lib/api/types.ts';

	interface Props {
		connectors: Connector[];
		api?: Api;
		oncreated?: (connector: Connector) => void;
	}

	let { connectors, api = defaultApi, oncreated }: Props = $props();

	// Only connectors with settings can be instanced; built-ins in the list
	// carry the field declarations the form renders from.
	const bases = $derived(
		connectors.filter((c) => c.instance_of === null && c.config_fields.length > 0)
	);
	let baseId = $state('');
	const base = $derived(bases.find((c) => c.connector_id === baseId) ?? bases[0]);
	let name = $state('');
	let values = $state<Record<string, string>>({});
	let busy = $state(false);
	let error = $state('');

	async function add() {
		if (!base) return;
		const config: Record<string, string> = {};
		for (const field of base.config_fields) {
			const value = (values[field.key] ?? '').trim();
			if (!value) {
				error = `${field.label} must not be empty`;
				return;
			}
			config[field.key] = value;
		}
		busy = true;
		error = '';
		try {
			const { data, error: failure } = await api.POST('/api/connectors', {
				body: { connector_id: base.connector_id, name: name.trim(), config }
			});
			if (!data) {
				error = errorText(failure, 'Adding failed');
				return;
			}
			name = '';
			values = {};
			oncreated?.(data);
		} catch {
			error = 'Network error';
		} finally {
			busy = false;
		}
	}
</script>

<div class="card">
	<strong>Add a source</strong>
	<p>
		<label>
			Connector<br />
			<select bind:value={baseId}>
				{#each bases as c (c.connector_id)}
					<option value={c.connector_id}>{c.name}</option>
				{/each}
			</select>
		</label>
	</p>
	<p>
		<label>
			Name<br />
			<input type="text" placeholder="My Blog" bind:value={name} />
		</label>
	</p>
	{#if base}
		{#each base.config_fields as field (field.key)}
			<p>
				<label>
					{field.label}<br />
					<input
						type={field.kind === 'url' ? 'url' : 'text'}
						placeholder={field.placeholder}
						bind:value={values[field.key]}
					/>
				</label>
				{#if field.help}<span class="meta">{field.help}</span>{/if}
			</p>
		{/each}
	{/if}
	<button type="button" disabled={busy || !base} onclick={add}>Add source</button>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</div>
