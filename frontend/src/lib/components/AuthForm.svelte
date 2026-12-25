<script lang="ts">
	import { goto } from '$app/navigation';
	import { errorText } from '#lib/api/client.ts';
	import type { Credentials, Me } from '#lib/api/types.ts';
	import { session } from '#lib/session.svelte.ts';

	interface Props {
		title: string;
		passwordAutocomplete: 'current-password' | 'new-password';
		submit: (credentials: Credentials) => Promise<{ data?: Me; error?: unknown }>;
	}

	let { title, passwordAutocomplete, submit }: Props = $props();

	let username = $state('');
	let password = $state('');
	let busy = $state(false);
	let error = $state('');

	async function onsubmit(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		error = '';
		try {
			const { data, error: failure } = await submit({ username, password });
			if (!data) {
				error = errorText(failure, `${title} failed`);
				return;
			}
			session.user = data;
			await goto('/dashboard');
		} catch {
			error = 'Network error';
		} finally {
			busy = false;
		}
	}
</script>

<h1>{title}</h1>
<form class="card" {onsubmit}>
	<p>
		<label>
			Username<br />
			<input
				name="username"
				autocomplete="username"
				required
				maxlength="64"
				bind:value={username}
			/>
		</label>
	</p>
	<p>
		<label>
			Password<br />
			<input
				name="password"
				type="password"
				autocomplete={passwordAutocomplete}
				required
				maxlength="256"
				minlength={passwordAutocomplete === 'new-password' ? 12 : undefined}
				bind:value={password}
			/>
		</label>
		{#if passwordAutocomplete === 'new-password'}
			<br /><span class="meta">At least 12 characters.</span>
		{/if}
	</p>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	<button disabled={busy}>{title}</button>
</form>
