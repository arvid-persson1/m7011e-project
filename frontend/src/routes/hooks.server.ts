import { auth } from "#lib/auth.ts";
import { svelteKitHandler } from "better-auth/svelte-kit";
import { building } from "$app/env";
import type { Handle } from "@sveltejs/kit/hooks"

export const handle: Handle = async function ({event, resolve}) {

    const session = await auth.api.getSession({
        headers: event.request.headers,
    })

    if (session) {
        // @ts-ignore silly ts errors
        event.locals.session = session.session;
        // @ts-ignore
        event.locals.user = session.user;
    }

    return svelteKitHandler({event, resolve, auth, building});
}