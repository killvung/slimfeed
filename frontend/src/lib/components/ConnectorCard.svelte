<script lang="ts">
	import { api as defaultApi, errorText, type Api } from '#lib/api/client.ts';
	import type { Connector, ConnectorPatch } from '#lib/api/types.ts';

	interface Props {
		connector: Connector;
		api?: Api;
		onupdated?: (connector: Connector) => void;
	}

	let { connector, api = defaultApi, onupdated }: Props = $props();

	let current = $derived(connector);
	let configText = $derived(JSON.stringify(current.config, null, 2));
	let busy = $state(false);
	let error = $state('');
	let saved = $state(false);

	type Parsed = { ok: true; config: Record<string, unknown> } | { ok: false; error: string };

	function parseConfig(text: string): Parsed {
		let value: unknown;
		try {
			value = JSON.parse(text);
		} catch (e) {
			return { ok: false, error: `Invalid JSON: ${(e as Error).message}` };
		}
		if (typeof value !== 'object' || value === null || Array.isArray(value)) {
			return { ok: false, error: 'Config must be a JSON object' };
		}
		return { ok: true, config: value as Record<string, unknown> };
	}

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

	async function saveConfig() {
		const parsed = parseConfig(configText);
		if (!parsed.ok) {
			saved = false;
			error = parsed.error;
			return;
		}
		saved = await patch({ config: parsed.config });
	}
</script>

<div class="card">
	<strong>{current.name}</strong>
	<span class="meta">[{current.category}] {current.engine}</span>
	<p class="meta">{current.description}</p>
	<label>
		<input type="checkbox" checked={current.enabled} disabled={busy} onchange={toggle} />
		enabled
	</label>
	<p>
		<textarea rows="4" aria-label="Config for {current.name}" bind:value={configText}></textarea>
	</p>
	<button type="button" disabled={busy} onclick={saveConfig}>Save config</button>
	{#if saved}<span class="meta" role="status">Saved</span>{/if}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</div>
