<script lang="ts">
    import Group from "#lib/components/group.svelte";
    import Header from "#lib/components/header.svelte";
    import { createGroup, getGroups, type GroupInfo } from "#lib/fetcher.ts";
    import { Content, Modal, Trigger } from "sv-popup";
    import {goto} from "$app/navigation";
    import { onMount } from "svelte";

    let groupPromise = $state<Promise<Array<GroupInfo>>>();

    function groupFormSubmitted(event:SubmitEvent) {
        event.preventDefault(); // Stop form from redirecting
        let name = (document.getElementById("name") as HTMLInputElement).value;

        createGroup(name).then((id) => {
            goto("/group/"+id);
        })
    }

    onMount(() => {
        groupPromise = getGroups();
    })
</script>
<svelte:head>
    <title>Your Groups | Timetracker</title> 
</svelte:head>
<Header/>
<main>
    <h1>Your Groups</h1>
    <div class="groups">
        {#await groupPromise}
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
                <form action="" onsubmit={groupFormSubmitted}>
                    <h2>Create new group</h2>
                    <div>
                        <label for="name">Name of group</label>
                        <input type="text" name="name" id="name">
                    </div>
                    <button>Submit</button>
                </form>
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