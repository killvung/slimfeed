<script lang="ts">
	import { api } from '#lib/api/client.ts';
	import AuthForm from '#lib/components/AuthForm.svelte';
</script>

<AuthForm
	title="Log in"
	passwordAutocomplete="current-password"
	submit={(body) => api.POST('/api/auth/login', { body })}
/>
<p>No account yet? <a href="/register">Register</a></p>
