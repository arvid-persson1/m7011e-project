import { getGroupInfo } from '#lib/fetcher.js';
import { error } from '@sveltejs/kit';

export async function load({params}) {
    const groupID = params.groupid;
    const groupInfo = await getGroupInfo(groupID);
    if (!groupInfo) {
        error(404);
    }
    return {groupID, groupInfo}
}