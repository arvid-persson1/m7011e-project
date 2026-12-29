import { serverApiFetch } from '#lib/server/serverapi.js';
import { error, redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';

type InviteInfo = {
    group_id: string,
    group_name: string,
    group_image_url: string,
    inviter_username: string,
    inviter_pfp_url: string,
    is_member: boolean
};

export const load: PageServerLoad = async({ request, fetch, params}) => {
    const inviteID = params.inviteid;
    const inviteInfo = await serverApiFetch<InviteInfo>(request.headers, fetch, "/invite/"+inviteID)
    console.log(inviteInfo);
    if (!inviteInfo) {
        error(404);
    }
    return {inviteID, inviteInfo }
}