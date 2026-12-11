import { defineEnvVars} from '@sveltejs/kit/env';

export const variables = defineEnvVars({
    BETTER_AUTH_SECRET: {},
    BETTER_AUTH_URL: {},
    KEYCLOAK_ID: {},
    KEYCLOAK_SECRET:{},
    KEYCLOAK_ISSUER: {}
})