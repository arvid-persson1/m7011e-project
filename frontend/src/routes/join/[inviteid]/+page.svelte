<script lang="ts">
    import { apiCall, Method } from "#lib/api.ts";
    import { authClient} from "#lib/client.ts";
    import { goto } from "$app/navigation";
    import { HOST_URL } from "$app/env/public";
    import Signinbutton from "#lib/components/signinbutton.svelte";
    import Callstatus from "#lib/components/callstatus.svelte";
    import Group from "#lib/components/group.svelte";
    import Errormsg from "#lib/components/errormsg.svelte";
    import User from "#lib/components/user.svelte";
    let { data } = $props();
    const session = authClient.useSession();
    let acceptPromise = $state<Promise<any>>();
    function acceptInvite() {
        const inviteDesc = data.inviteInfo; 
        if (!inviteDesc) {return;}
        acceptPromise = apiCall("/invite/"+data.inviteID,Method.POST).then(() => {
            goToGroup();
        })
    }
    
    function goToGroup() {
        const inviteDesc = data.inviteInfo; 
        goto(HOST_URL+"/group/"+inviteDesc.group_id);
    }

</script>
<main>
<div class="container">
    {#if $session.data && data.inviteInfo}
        {@const invite = data.inviteInfo}
        <div class="info">
            <User username={invite.inviter_username} pfpurl={invite.inviter_pfp_url} vertical></User>
            <p>has invited you to join</p>
        </div>
        <Group groupInfo={{id: data.inviteID, name: data.inviteInfo.group_name, image: data.inviteInfo.group_image_url}}></Group>
        
        {#if data.inviteInfo.is_member}
            <h1>You're already a member of {data.inviteInfo.group_name}</h1>
            <button onclick={goToGroup}>Go to group</button>
        {:else}
            <div class="padding"></div>
            {@const username = $session.data.user.name}
            {#snippet accept()}
            <button onclick={acceptInvite}>Accept as {username}</button>
            {/snippet}
            
            <Callstatus loadingMessage="Joining group..." promise={acceptPromise} successMessage="Group joined!" content={accept}></Callstatus>
        {/if}
    {:else}
        {#if $session.isPending}
            <p>Loading...</p>
        {:else}
            <h1>You must be logged in to accept this invite</h1>
            <Signinbutton></Signinbutton>
        {/if}
    {/if}
</div>
</main>

<style>
    .container {
        margin-top: var(--padding-l);
        background-color: white;
        padding: var(--padding-l);
        text-align: center;
    }
    .info {
        display: flex;
        justify-content: center;
        gap: var(--padding-l);
        align-items: center;
    }
    .padding {
        height: var(--padding-l);
    }
</style>