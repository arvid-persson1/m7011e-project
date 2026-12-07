import { redirect } from '@sveltejs/kit';

export function load() {
	// Redirect /group to /groups
	redirect(308, '/groups');
}