<script lang="ts">
	import { api } from '#lib/api/client.ts';
	import AuthForm from '#lib/components/AuthForm.svelte';
</script>

<AuthForm
	title="Register"
	passwordAutocomplete="new-password"
	submit={(body) => api.POST('/api/auth/register', { body })}
/>
<p>Already registered? <a href="/login">Log in</a></p>
