import { betterAuth } from "better-auth";
import { genericOAuth } from "better-auth/plugins";
import { getRequestEvent } from "$app/server";
import { sveltekitCookies } from "better-auth/svelte-kit";
import { KEYCLOAK_SECRET, KEYCLOAK_ID, KEYCLOAK_ISSUER, BETTER_AUTH_SECRET } from "$app/env/private";
import { HOST_URL } from "$app/env/public";
import { keycloak } from "better-auth/plugins";

export const auth = betterAuth({
    plugins: [
        genericOAuth({
            config: [
                keycloak({
                    clientId: KEYCLOAK_ID.toString(),
                    clientSecret: KEYCLOAK_SECRET.toString(),
                    issuer: KEYCLOAK_ISSUER.toString(),
                    scopes: ["openid", "profile", "email"],
                    pkce: true,
                    redirectURI: HOST_URL.toString()+"/api/auth/callback/keycloak"
                }
            )
        ]
    }),
    sveltekitCookies(getRequestEvent),
    ],
    baseURL: HOST_URL.toString(),
    secret: BETTER_AUTH_SECRET.toString(),
    account: {
        storeAccountCookie: true,
    },
    session: {
        cookieCache: {
            enabled: true,
            maxAge: 5 * 60,
        }
    },

});