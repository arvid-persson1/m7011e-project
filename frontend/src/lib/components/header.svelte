<script lang="ts">
    import {authClient} from "#lib/client.ts";
    const session = authClient.useSession();
</script>

<div class="headercontainer">
    <header>
        <a href="/" class="logo">Timetracker</a>
        {#if $session.data}
            <a href="/group" class="groups">Groups</a>
        {:else}
            <span></span> <!--To keep grid happy-->
        {/if}
        <div class="userdiv">
            {#if $session.data}
                <a href="/user/julia" class="profile">{$session.data.user.name}</a>
                <button
                onclick={async () => {
                  await authClient.signOut();
                }}
                >
                Sign Out
                </button>
            {:else}
                <button
                    onclick={async () => {
                        await authClient.signIn.social({
                            provider: "keycloak",
                        })
                    }}
                >
                    Sign in    
                </button>
            {/if}
        </div>
    </header>
</div>

<style>
    .headercontainer{
        background-color: var(--accent-subtle);
        display: flex;
        justify-content: center;
    }
    header > a {
        user-select: none;
        color: black;
        text-decoration: none;
    }
    header > a:hover {
        color: white;
        background-color: black;
    }
    .groups {
        text-align: center;
    }
    .profile {
        text-align: right;
    }
    .userdiv {
        display: flex;
        justify-content: end;
        gap: var(--padding-m);
    }
    header {
        display: grid;
        grid-template-columns: 1fr 1fr 1fr;
        font-size: 2em;
        padding: 0.5em;
        max-width: var(--main-width);
        flex-grow: 1;
    }
    
</style>