<script lang="ts">
	import { onMount } from 'svelte';
	import type { Density } from '#lib/density.ts';

	interface Props {
		onchange: (density: Density) => void;
	}

	let { onchange }: Props = $props();

	const OPTIONS: { value: Density; label: string }[] = [
		{ value: 'compact', label: 'Compact' },
		{ value: 'classic', label: 'Classic' },
		{ value: 'card', label: 'Card' }
	];

	let density = $state<Density>('classic');

	function apply(next: Density) {
		density = next;
		localStorage.setItem('slimfeed-density', next);
		onchange(next);
	}

	onMount(() => {
		const saved = localStorage.getItem('slimfeed-density');
		if (saved === 'compact' || saved === 'classic' || saved === 'card') {
			density = saved;
			onchange(saved);
		}
	});
</script>

<span class="density-toggle" role="group" aria-label="Feed density">
	{#each OPTIONS as option (option.value)}
		<button
			type="button"
			aria-pressed={density === option.value}
			onclick={() => apply(option.value)}
		>
			{option.label}
		</button>
	{/each}
</span>

<style>
	.density-toggle {
		display: inline-flex;
		gap: 0.3rem;
		padding: 0.25rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-pill);
		background: var(--surface-alt);
	}

	.density-toggle button {
		border-color: transparent;
		background: transparent;
	}

	.density-toggle button[aria-pressed='true'] {
		background: var(--accent);
		color: var(--accent-fg);
	}
</style>
