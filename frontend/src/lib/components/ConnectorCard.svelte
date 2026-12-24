<script lang="ts">
	import { api as defaultApi, errorText, type Api } from '#lib/api/client.ts';
	import type { Connector, ConnectorPatch } from '#lib/api/types.ts';

	interface Props {
		connector: Connector;
		api?: Api;
		onupdated?: (connector: Connector) => void;
		ondeleted?: (connector: Connector) => void;
	}

	let { connector, api = defaultApi, onupdated, ondeleted }: Props = $props();

	let current = $derived(connector);
	let busy = $state(false);
	let error = $state('');
	let saved = $state(false);

	// One text value per declared config field, seeded from the saved config.
	// The server declares the fields and validates the patch; this form only
	// renders them, so adding a setting needs no frontend change.
	function seedValues(c: Connector): Record<string, string> {
		const config = c.config as Record<string, unknown>;
		return Object.fromEntries(
			c.config_fields.map((field) => [field.key, String(config[field.key] ?? '')])
		);
	}

	// Seeded once from props on purpose; patch() reseeds from the server reply.
	// svelte-ignore state_referenced_locally
	let values = $state<Record<string, string>>(seedValues(connector));

	async function patch(body: ConnectorPatch): Promise<boolean> {
		busy = true;
		error = '';
		saved = false;
		try {
			const { data, error: failure } = await api.PATCH('/api/connectors/{id}', {
				params: { path: { id: current.connector_id } },
				body
			});
			if (!data) {
				error = errorText(failure, 'Saving failed');
				return false;
			}
			current = data;
			values = seedValues(data);
			onupdated?.(data);
			return true;
		} catch {
			error = 'Network error';
			return false;
		} finally {
			busy = false;
		}
	}

	async function toggle(event: Event & { currentTarget: HTMLInputElement }) {
		const input = event.currentTarget;
		if (!(await patch({ enabled: input.checked }))) input.checked = current.enabled;
	}

	async function remove() {
		busy = true;
		error = '';
		try {
			const { error: failure } = await api.DELETE('/api/connectors/{id}', {
				params: { path: { id: current.connector_id } }
			});
			if (failure) {
				error = errorText(failure, 'Deleting failed');
				return;
			}
			ondeleted?.(current);
		} catch {
			error = 'Network error';
		} finally {
			busy = false;
		}
	}

	async function saveConfig() {
		const config: Record<string, string> = {};
		for (const field of current.config_fields) {
			const value = (values[field.key] ?? '').trim();
			if (!value) {
				saved = false;
				error = `${field.label} must not be empty`;
				return;
			}
			config[field.key] = value;
		}
		saved = await patch({ config });
	}
</script>

<div class="card">
	<strong>{current.name}</strong>
	<span class="meta">[{current.category}] {current.engine}</span>
	<p class="meta">{current.description}</p>
	{#if current.last_error}
		<p class="error">
			last fetch failed: {current.last_error} ({current.consecutive_failures} in a row)
		</p>
	{:else if current.last_success_at !== null}
		<p class="meta">
			last fetched {new Date(current.last_success_at * 1000)
				.toISOString()
				.slice(0, 16)
				.replace('T', ' ')} UTC
		</p>
	{/if}
	<label>
		<input type="checkbox" checked={current.enabled} disabled={busy} onchange={toggle} />
		enabled
	</label>
	{#each current.config_fields as field (field.key)}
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
	{#if current.config_fields.length > 0}
		<button type="button" disabled={busy} onclick={saveConfig}>Save config</button>
	{/if}
	{#if current.instance_of !== null}
		<button type="button" disabled={busy} onclick={remove}>Delete</button>
	{/if}
	{#if saved}<span class="meta" role="status">Saved</span>{/if}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</div>
