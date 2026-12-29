import { type GroupInfo } from "#lib/apitypes.ts";
import { serverApiFetch } from '#lib/server/serverapi.js';
import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';

export type MemberInfo = {
    user_id: string,
    username: string,
    pfp_url: string,
    role: "Member" | "Admin"
}

export type MemberTable = {
    [key: string]: MemberInfo
}

export const load: PageServerLoad = async({ request, fetch, params}) => {
    const groupID = params.groupid;
    const groupInfo = await serverApiFetch<GroupInfo>(request.headers, fetch, "/group/"+groupID)
    if (!groupInfo) {
        error(404);
    }
    const members = await serverApiFetch<Array<MemberInfo>>(request.headers, fetch, "/group/"+groupID+"/members");
    const memberTable:MemberTable = {};
    for (let member of members) {
        memberTable[member.user_id] = member;
    }
    return {groupID, groupInfo, memberTable}
}