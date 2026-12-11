import { betterAuth } from "better-auth";
import { genericOAuth } from "better-auth/plugins";
import { getRequestEvent } from "$app/server";
import { sveltekitCookies } from "better-auth/svelte-kit";
import { KEYCLOAK_SECRET, KEYCLOAK_ID, KEYCLOAK_ISSUER, BETTER_AUTH_URL, BETTER_AUTH_SECRET } from "$app/env/private";
export const auth = betterAuth({
    plugins: [
        genericOAuth({
            config: [
            {
                providerId: "keycloak",
                clientId: KEYCLOAK_ID,
                clientSecret: KEYCLOAK_SECRET,
                discoveryUrl: KEYCLOAK_ISSUER+"/.well-known/openid-configuration",
                scopes: ["openid", "profile", "email"],
                pkce: true,
                redirectURI: BETTER_AUTH_URL+"/api/auth/callback/keycloak"
            }
            ]
        }),
        sveltekitCookies(getRequestEvent),
    ],
    baseURL: BETTER_AUTH_URL,
    secret: BETTER_AUTH_SECRET,
    
});