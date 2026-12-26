import { getGroupInfo } from '#lib/fetcher.js';
import { serverApiFetch } from '#lib/server/serverapi.js';
import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async({ request, fetch, params}) => {
    const groupID = params.groupid;
    const groupInfo = await serverApiFetch(request.headers, fetch, "/group/"+groupID)
    if (!groupInfo) {
        error(404);
    }
    return {groupID, groupInfo}
}