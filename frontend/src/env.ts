import { defineEnvVars} from '@sveltejs/kit/env';
import { building } from '$app/env'


// ENV variables optional when building but required when starting the app
// If not optional, the image build fails in CD
function build_optional(value:String|undefined, defaultV:String = "none") {
    
    if (building && value === undefined) {
        return defaultV;
    }
    if (value === undefined) {
        throw Error("Missing value")
    }
    return value;
}

export const variables = defineEnvVars({
    BETTER_AUTH_SECRET: {
	    schema: (value) => {return build_optional(value)}
    },
    HOST_URL: {
        schema: (value) => {return build_optional(value, "http://localhost")}, // Needs a default address value
        public: true
    },
    KEYCLOAK_ID: {
        schema: (value) => {return build_optional(value)}
    },
    KEYCLOAK_SECRET:{
        schema: (value) => {return build_optional(value)}
    },
    KEYCLOAK_ISSUER: {
        schema: (value) => {return build_optional(value)}
    },
    PUBLIC_API_URL: {
        schema: (value) => {return build_optional(value)},
        public: true
    }
})