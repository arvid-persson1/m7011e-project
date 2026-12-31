import { type UserInfo } from "#lib/apitypes.ts";
import { serverApiFetch } from '#lib/server/serverapi.js';
import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';


export const load: PageServerLoad = async({ request, fetch, params}) => {
    const userID = params.userid;
    const userData = await serverApiFetch<UserInfo>(request.headers, fetch, "/user/"+userID)
    if (!userData) {
        error(404);
    }
    return {userID, userData}
}