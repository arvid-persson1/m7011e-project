<script lang="ts">
    import Group from "#lib/components/group.svelte";
    import { type GroupInfo } from "#lib/apitypes.ts";
    import { Content, Modal, Trigger } from "sv-popup";
    import {goto} from "$app/navigation";
    import Callstatus from "#lib/components/callstatus.svelte";
    import { apiCall, apiFetch, Method } from "#lib/api.ts";

    let createGroupPromise = $state<null|Promise<string>>();
    
    async function getGroups() {
        return await apiFetch<Array<GroupInfo>>("/groups");
    }

    function groupFormSubmitted(event:SubmitEvent) {
        event.preventDefault(); // Stop form from redirecting
        let name = (document.getElementById("name") as HTMLInputElement).value;
        createGroupPromise = apiCall<string>("/group/", Method.POST, name);
        createGroupPromise.then((id:string) => {
            goto("/group/"+id);
        });
    }
</script>
<svelte:head>
    <title>Your Groups | Timetracker</title> 
</svelte:head>

<main>
    <h1>Your Groups</h1>
    <div class="groups">
        {#await getGroups()}
            <p>Loading...</p>
        {:then groups} 
            {#each groups as group}
                <Group groupInfo={group}/>
            {/each}
        {/await}
    </div>
    <Modal basic>
        <Content>
            <div>
                {#snippet groupForm()}
                    <form action="" onsubmit={groupFormSubmitted}>
                        
                        <h2>Create new group</h2>
                        <div>
                            <label for="name">Name of group</label>
                            <input type="text" name="name" id="name">
                        </div>
                        <button>Submit</button>
                    </form>
                {/snippet}
                <Callstatus promise={createGroupPromise} successMessage="Group created!" content={groupForm} loadingMessage="Creating group..."></Callstatus>
            </div>
        </Content>
        <Trigger>
            <button>Create new group</button>
        </Trigger>
    </Modal>
</main>

<style>
    form {
        display: flex;
        flex-direction: column;
        font-size: larger;
        gap: var(--padding-m);
    }
    form > div {
        display: flex;
        flex-direction: column;    
    }
    .groups {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
        gap: var(--padding-s);
        margin-bottom: var(--padding-l);
    }
</style>