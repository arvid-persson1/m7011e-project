<script lang="ts">
    import { apiCall, Method } from "#lib/api.ts";
    import { authClient} from "#lib/client.ts";
    import { goto } from "$app/navigation";
    import { HOST_URL } from "$app/env/public";
    import Errormsg from "#lib/components/errormsg.svelte";
    let { data } = $props();
    let error = $state(""); 
    const session = authClient.useSession();
    function acceptInvite() {
        apiCall("/invite/"+data.inviteID,Method.POST).then(() => {
            goto(HOST_URL+"/groups/"+data.inviteInfo.group_id);
        }).catch((err) => {
            error = err.toString()
        })
    }
</script>

<h1>You've been invited to join {data.inviteInfo}</h1>
<button onclick={acceptInvite}>Accept as {$session.data.user.name}</button>
<Errormsg msg={error}></Errormsg>