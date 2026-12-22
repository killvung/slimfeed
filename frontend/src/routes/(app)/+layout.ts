import { error, redirect } from '@sveltejs/kit';
import { api } from '#lib/api/client.ts';
import { session } from '#lib/session.svelte.ts';
import type { LayoutLoad } from './$types';

export const load: LayoutLoad = async ({ fetch }) => {
	const { data, response } = await api.GET('/api/me', { fetch });
	if (response.status === 401) {
		session.user = null;
		redirect(307, '/login');
	}
	if (!data) error(response.status, 'Could not load your account');
	session.user = data;
	return { user: data };
};
