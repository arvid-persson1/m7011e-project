
import { authClient } from "#lib/auth-client.ts";
import { PUBLIC_API_URL, HOST_URL } from "$app/env/public";
import { goto } from "$app/navigation";

export enum Method {
    GET = "GET",
    POST = "POST",
    DELETE = "DELETE",
    PUT = "PUT",
    PATCH = "PATCH",
}

let cachedToken = "";
let cacheExpireTime:Date;
async function getKeycloakAccessToken(): Promise<string> {
    if (cachedToken && cacheExpireTime) {
        if (Date.now() < cacheExpireTime.getTime()) {
            return cachedToken;
        }
    }
    const { data, error } =
        await authClient.getAccessToken({
        useAccountCookie: true,
        });
    if (error || !data?.accessToken) {
        throw new Error(
        error?.message ?? "Could not retrieve Keycloak access token"
        );
    }
    cachedToken = data.accessToken;
    if (data.accessTokenExpiresAt) {
        cacheExpireTime = data.accessTokenExpiresAt;
    }
    return data.accessToken;
}

export async function assertApiAccess() {
    try {
        // If this succedes we got api access
        let token = await getKeycloakAccessToken();
    } catch (e) {
        // If we can't access the api, we might as well log out
        authClient.signOut().then(() => {
            goto(HOST_URL.toString());
        })
    }
}

export async function apiCall<T>(
    path: string,
    method: Method,
    body: string | null = null
): Promise<T> {
    return apiFetch<T>(
        path,
        {
            method: method,
            body: body
        }
    )
}

// Generic API function
export async function apiFetch<T>(
    path: string,
    options: RequestInit = {}
): Promise<T> {
    const token = await getKeycloakAccessToken();

    const response = await fetch(`${PUBLIC_API_URL}${path}`, {
        ...options,
        headers: {
        ...options.headers,
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
        },
    });

    if (response.status === 401) {
        throw new Error("Unauthorized: please log in again");
    }

    if (!response.ok) {
        throw new Error(`API error: ${response.status}`);
    }
    const contentType = response.headers.get("content-type");
    
    if(contentType && contentType.indexOf("application/json") !== -1) {
        const object = await response.json(); 
        return object;
    } else {
        // Treat as text
        return response.text() as Promise<T>;
    } 
}
