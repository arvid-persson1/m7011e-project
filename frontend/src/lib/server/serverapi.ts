
import { authClient } from "#lib/auth-client.ts";
import { auth } from "#lib/auth.ts";
import { PUBLIC_API_URL } from "$app/env/public";
import { error, redirect } from "@sveltejs/kit";

async function getKeycloakAccessToken(clientHeaders:Headers): Promise<string> {
    const tokenResult = await auth.api.getAccessToken({
        body: { useAccountCookie: true },
        headers: clientHeaders
    });

    const accessToken = tokenResult.accessToken;

    if (!accessToken) {
        error(401)
    }

    return accessToken;
}

/**
 * 
 * @param clientHeaders used for auth
 * @param path api endpoint
 * @param options 
 * @returns 
 */
export async function serverApiFetch<T>(
    clientHeaders: Headers,
    serverFetch: (input: RequestInfo | URL, init?: RequestInit) => Promise<Response>,
    path: string,
    options: RequestInit = {}
): Promise<T> {

    const session = await auth.api.getSession({
        headers: clientHeaders
    });

    if (!session) {
        redirect(303, "/")
    }

    const token = await getKeycloakAccessToken(clientHeaders);

    const response = await serverFetch(`${PUBLIC_API_URL}${path}`, {
        ...options,
        headers: {
        ...options.headers,
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
        },
    });

    if (!response.ok) {
        error(response.status,"Backend error");
    }

    return response.json() as Promise<T>;
}
