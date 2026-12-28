<script lang="ts">
    import { apiCall, Method } from "#lib/api.ts";
    import { authClient} from "#lib/client.ts";
    import { goto } from "$app/navigation";
    import { HOST_URL } from "$app/env/public";
    import Errormsg from "#lib/components/errormsg.svelte";
    import Signinbutton from "#lib/components/signinbutton.svelte";
    import Header from "#lib/components/header.svelte";
    import Callstatus from "#lib/components/callstatus.svelte";
    let { data } = $props();
    const session = authClient.useSession();
    let acceptPromise = $state<Promise<any>>();
    function acceptInvite() {
        const inviteDesc = data.inviteDescription; 
        if (!inviteDesc) {return;}
        acceptPromise = apiCall("/invite/"+data.inviteID,Method.POST).then(() => {
            goto(HOST_URL+"/group/"+inviteDesc.group_id);
        })
    }
</script>
<Header></Header>
{#if $session.data && data.inviteDescription}
    <h1>You've been invited to join {data.inviteDescription.group_name}</h1>
    {#snippet accept()}
    <button onclick={acceptInvite}>Accept as {$session.data.user.name}</button>
    {/snippet}
    
    <Callstatus loadingMessage="Joining group..." promise={acceptPromise} successMessage="Group joined!" content={accept}></Callstatus>
    
{:else}
    <h1>You must be logged in to accept this invite</h1>
    <Signinbutton></Signinbutton>
{/if}