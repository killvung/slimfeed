<script lang="ts">
	import { onMount } from 'svelte';

	let theme = $state<'light' | 'dark'>('light');

	function apply(next: 'light' | 'dark') {
		theme = next;
		document.documentElement.dataset.theme = next;
		localStorage.setItem('slimfeed-theme', next);
	}

	onMount(() => {
		const saved = localStorage.getItem('slimfeed-theme');
		if (saved === 'dark' || saved === 'light') apply(saved);
		else if (window.matchMedia?.('(prefers-color-scheme: dark)').matches) apply('dark');
	});
</script>

<button type="button" onclick={() => apply(theme === 'dark' ? 'light' : 'dark')}>
	{theme === 'dark' ? 'Light mode' : 'Dark mode'}
</button>
