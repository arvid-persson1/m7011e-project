
import { authClient } from "#lib/auth-client.ts";
import { PUBLIC_API_URL } from "$app/env/public";

export enum Method {
    GET = "GET",
    POST = "POST",
    DELETE = "DELETE",
    PUT = "PUT",
    PATCH = "PATCH",
}

async function getKeycloakAccessToken(): Promise<string> {
    const { data, error } =
        await authClient.getAccessToken({
        useAccountCookie: true,
        });
    
    if (error || !data?.accessToken) {
        throw new Error(
        error?.message ?? "Could not retrieve Keycloak access token"
        );
    }

    return data.accessToken;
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

    return response.json() as Promise<T>;
}
