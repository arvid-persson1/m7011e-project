<script lang="ts">
    import {authClient} from "#lib/client.ts";
</script>

<button
    onclick={async () => {
        await authClient.signIn.social({
            provider: "keycloak",
        })
    }}
>
    Sign in    
</button>